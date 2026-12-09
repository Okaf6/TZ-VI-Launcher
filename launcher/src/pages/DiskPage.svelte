<script lang="ts">
  // What the launcher takes on disk: each build split into program, shader caches, logs,
  // leftovers and saves, and the launcher's own folders. Caches, logs, leftovers and old save
  // backups can be cleaned here; saves and mods never are.
  import { HardDrive, RefreshCw, FolderOpen, Eraser, Boxes } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { bytes, grouped } from "$lib/services/format";
  import type { DiskPart, DiskReport } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";

  let report = $state<DiskReport | null>(null);
  let loading = $state(false);
  let cleaning = $state<string | null>(null);
  let pending = $state<{ build: string | null; name: string; part: DiskPart } | null>(null);
  let confirmOpen = $state(false);

  async function load() {
    loading = true;
    // The last measure shows at once; the new one replaces it when done.
    if (!report) report = (await api.diskUsage(true).catch(() => null)) ?? null;
    const r = await app.run(() => api.diskUsage());
    if (r) report = r;
    loading = false;
  }
  /** Our own Clean returns the new report: the change it signals needs no second measure. */
  let ownClean = false;
  onMount(() => {
    void load();
    // Anything that changed elsewhere (a removed build, a cleared cache) is measured again.
    return changes.listen(() => {
      if (ownClean) ownClean = false;
      else void load();
    });
  });

  /** A colour for each kind of part, the same in the bar and the list. */
  const COLORS: Record<string, string> = {
    program: "var(--accent)",
    cache: "#38bdf8",
    "kept-cache": "#6366f1",
    logs: "#a1a1aa",
    leftovers: "var(--warn)",
    data: "var(--ok)",
    "launcher-cache": "#38bdf8",
    backups: "var(--warn)",
    "kept-saves": "var(--ok)",
    "removed-saves": "#34d399",
    tools: "var(--accent)",
    settings: "#a1a1aa",
  };
  const color = (key: string) => COLORS[key] ?? "#71717a";

  const used = $derived(report?.capacity != null && report.free != null ? report.capacity - report.free : null);
  const launcherShare = $derived(report?.capacity ? report.bytes / report.capacity : 0);
  const otherShare = $derived(report?.capacity && used !== null ? Math.max(0, used - report.bytes) / report.capacity : 0);
  const lowSpace = $derived(report?.free != null && report.free < 20 * 2 ** 30);
  const launcherTotal = $derived(report ? report.launcher.reduce((a, p) => a + p.bytes, 0) : 0);

  function ask(build: string | null, name: string, part: DiskPart) {
    pending = { build, name, part };
    confirmOpen = true;
  }

  const confirmText = $derived.by(() => {
    const p = pending?.part;
    if (!p) return { title: "", body: "" };
    const size = bytes(p.bytes);
    switch (p.key) {
      case "cache":
        return { title: `Clear ${pending?.name}'s shader caches?`, body: `Frees about ${size}. The next start translates and builds the shaders again, so the first minutes stutter or the start takes longer. Your saves and settings stay.` };
      case "logs":
        return { title: `Delete ${pending?.name}'s logs?`, body: `Frees ${size}. Sessions already on the Sessions page keep their numbers; the crash helper can't read crashes from before this.` };
      case "leftovers":
        return { title: `Delete ${pending?.name}'s leftovers?`, body: `Frees ${size}: downloads from an unfinished install and a source build's compile output. The next update of a source build compiles from scratch.` };
      case "launcher-cache":
        return { title: "Clear the launcher cache?", body: `Frees ${size}. Pictures and GitHub answers are fetched again when a page needs them.` };
      case "backups":
        return { title: "Delete older save backups?", body: "Keeps the newest 3 backups of the game's saves and deletes the rest. Deleted backups can't be brought back. Kept saves are not touched." };
      default:
        return { title: `Clean ${p.label}?`, body: `Frees ${size}.` };
    }
  });

  async function clean() {
    if (!pending) return;
    const { build, part } = pending;
    cleaning = `${build ?? "launcher"}:${part.key}`;
    const before = report?.bytes ?? 0;
    ownClean = true;
    const r = await app.run(() => api.diskClean(build, part.key));
    ownClean = false;
    cleaning = null;
    if (r) {
      report = r;
      toasts.show(`Freed ${bytes(Math.max(0, before - r.bytes))}.`, "ok");
    }
  }

  const busyFor = (id: string) => app.running === id;
</script>

{#snippet bar(parts: DiskPart[], total: number)}
  <div class="flex h-2 overflow-hidden rounded-full bg-white/6">
    {#each parts.filter((p) => p.bytes > 0) as p (p.key)}
      <div class="grow-x h-full" style:width="{total ? Math.max(0.6, (p.bytes / total) * 100) : 0}%" style:background={color(p.key)} title="{p.label}: {bytes(p.bytes)}"></div>
    {/each}
  </div>
{/snippet}

{#snippet rows(build: string | null, name: string, parts: DiskPart[], running: boolean)}
  <div class="divide-y divide-line">
    {#each parts as p (p.key)}
      <div class="flex items-center gap-4 px-5 py-3">
        <span class="size-2.5 shrink-0 rounded-full" style:background={color(p.key)}></span>
        <div class="min-w-0 flex-1">
          <p class="text-[13px] font-semibold">{p.label}</p>
          <p class="text-xs text-muted">{p.about}</p>
        </div>
        <div class="w-28 shrink-0 text-right">
          <p class="num text-[17px] leading-none {p.bytes ? '' : 'text-faint'}">{p.bytes ? bytes(p.bytes) : "Empty"}</p>
          {#if p.files}<p class="mt-0.5 text-[11px] text-faint">{grouped(p.files)} {p.files === 1 ? "file" : "files"}</p>{/if}
        </div>
        <div class="w-36 shrink-0 text-right">
          {#if p.clean}
            <Button
              size="sm"
              variant="ghost"
              disabled={running || cleaning !== null}
              title={running ? "Close the game first" : undefined}
              onclick={() => ask(build, name, p)}
            >
              {#if cleaning === `${build ?? "launcher"}:${p.key}`}<RefreshCw class="size-3.5 animate-spin" />{:else}<Eraser class="size-3.5" />{/if}{p.clean}
            </Button>
          {/if}
        </div>
      </div>
    {/each}
  </div>
{/snippet}

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <div class="mb-6 flex items-end gap-4">
    <div class="flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><HardDrive /></span>Disk usage</h1>
      <p class="mt-1 text-muted">What each build and the launcher take, and what can go. Saves and mods are never cleaned here.</p>
    </div>
    <Button variant="ghost" size="sm" onclick={() => void app.run(() => api.openRoot())}><FolderOpen class="size-3.5" />Open folder</Button>
    <Button variant="secondary" size="sm" disabled={loading} onclick={() => void load()}><RefreshCw class="size-3.5 {loading ? 'animate-spin' : ''}" />Measure again</Button>
  </div>

  {#if !report}
    <div class="flex flex-col gap-4" aria-busy="true">
      <div class="h-36 skeleton rounded-xl"></div>
      <div class="h-64 skeleton rounded-xl"></div>
      <p class="text-center text-xs text-faint">Measuring the folders. Large builds take a few seconds.</p>
    </div>
  {:else}
    <section class="panel rise mb-6 overflow-hidden p-0" style="--i: 0">
      <div class="grid grid-cols-3 divide-x divide-line border-b border-line">
        <div class="px-5 py-4">
          <p class="eyebrow">The launcher takes</p>
          <p class="num mt-1.5 text-[32px] leading-none">{bytes(report.bytes)}</p>
        </div>
        <div class="px-5 py-4">
          <p class="eyebrow">Free on the drive</p>
          <p class="num mt-1.5 text-[32px] leading-none" style:color={lowSpace ? "var(--bad)" : "var(--text)"}>{report.free != null ? bytes(report.free) : "—"}</p>
          {#if report.capacity}<p class="mt-1 text-[11px] text-faint">of {bytes(report.capacity)}</p>{/if}
        </div>
        <div class="px-5 py-4">
          <p class="eyebrow">Can be cleaned</p>
          <p class="num mt-1.5 text-[32px] leading-none" style:color={report.cleanable ? "var(--warn)" : "var(--text)"}>{bytes(report.cleanable)}</p>
          <p class="mt-1 text-[11px] text-faint">Caches, logs, leftovers and older save backups</p>
        </div>
      </div>
      {#if report.capacity}
        <div class="px-5 py-4">
          <div class="flex h-2.5 overflow-hidden rounded-full bg-white/6">
            <div class="grow-x h-full bg-accent" style:width="{Math.max(0.5, launcherShare * 100)}%" title="The launcher: {bytes(report.bytes)}"></div>
            <div class="grow-x h-full bg-white/25" style:width="{otherShare * 100}%" title="Everything else on the drive"></div>
          </div>
          <div class="mt-2 flex flex-wrap gap-x-5 gap-y-1 text-[11px] text-muted">
            <span class="flex items-center gap-1.5"><span class="size-2 rounded-full bg-accent"></span>The launcher</span>
            <span class="flex items-center gap-1.5"><span class="size-2 rounded-full bg-white/25"></span>Everything else</span>
            <span class="flex items-center gap-1.5"><span class="size-2 rounded-full bg-white/6 ring-1 ring-white/15"></span>Free</span>
            {#if lowSpace}<span class="text-bad">Under 20 GB free: updates and shader caches may not fit.</span>{/if}
          </div>
        </div>
      {/if}
    </section>

    <h2 class="mb-3 eyebrow">Builds {#if report.builds.length}<span class="ml-1 text-faint">{report.builds.length}</span>{/if}</h2>
    {#if report.builds.length === 0}
      <Empty title="No builds installed" body="Installed builds and what they take show here." />
    {:else}
      <div class="mb-8 flex flex-col gap-4">
        {#each report.builds as b, k (b.id)}
          <section class="panel rise overflow-hidden p-0" style="--i: {k + 1}" data-jump="disk-{b.id}">
            <div class="flex items-center gap-4 px-5 pt-4 pb-3">
              <span class="icon-well size-9"><Boxes class="size-4" /></span>
              <div class="min-w-0 flex-1">
                <button type="button" class="truncate font-display text-[19px] leading-tight font-bold tracking-wide uppercase hover:text-accent-strong" onclick={() => app.openBuild(b.id)}>{b.name}</button>
                <p class="text-[11px] text-faint">{busyFor(b.id) ? "Playing now: close the game to clean it" : `${Math.round((b.bytes / Math.max(1, report.bytes)) * 100)}% of the launcher's folder`}</p>
              </div>
              <p class="num text-[26px] leading-none">{bytes(b.bytes)}</p>
              <Button size="sm" variant="ghost" title="Open the build's folder" onclick={() => void app.run(() => api.openBuild(b.id, "app"))}><FolderOpen class="size-3.5" /></Button>
            </div>
            <div class="px-5 pb-4">{@render bar(b.parts, b.bytes)}</div>
            <div class="border-t border-line">{@render rows(b.id, b.name, b.parts, busyFor(b.id))}</div>
          </section>
        {/each}
      </div>
    {/if}

    <h2 class="mb-3 eyebrow">The launcher's own folders</h2>
    <section class="panel rise overflow-hidden p-0" style="--i: {report.builds.length + 1}" data-jump="disk-launcher">
      <div class="px-5 pt-4 pb-4">{@render bar(report.launcher, launcherTotal)}</div>
      <div class="border-t border-line">{@render rows(null, "the launcher", report.launcher, false)}</div>
    </section>
  {/if}
</div>

<Confirm bind:open={confirmOpen} title={confirmText.title} body={confirmText.body} action={pending?.part.clean ?? "Clean"} danger onConfirm={() => void clean()} />
