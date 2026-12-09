<script lang="ts">
  import { FolderOpen, FolderInput, RotateCcw, Archive, Check, Save, Users, Layers } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { bytes, dateTimeOfEpoch } from "$lib/services/format";
  import type { SaveInfo, SaveSlot, SavesView } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Select from "$lib/components/ui/Select.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";

  let build = $state(app.selected?.id ?? app.installs[0]?.id ?? "");
  let view = $state<SavesView | null>(null);
  let busy = $state(false);
  let pending = $state<SaveInfo | null>(null);
  let confirmOpen = $state(false);

  const shared = $derived(!!view?.custom);
  const buildName = $derived(app.installs.find((i) => i.id === build)?.name ?? build);
  const where = $derived(shared ? "the shared save folder" : buildName);
  const canUse = $derived(shared || !!build);

  async function load() {
    view = await app.run(() => api.saves(build || null));
  }

  $effect(() => {
    void build;
    void load();
  });

  /** The slots worth showing: no profile, no settings, each title once. */
  function stories(slots: SaveSlot[]): string[] {
    const seen = new Set<string>();
    const out: string[] = [];
    for (const s of slots) {
      if (s.name === "Player" || s.name === "SettingsProfileSettings") continue;
      const t = s.title.replace(/^\(Autosave\)\s*/, "") || s.name;
      if (!seen.has(t)) {
        seen.add(t);
        out.push(t);
      }
    }
    return out;
  }
  const latest = (slots: SaveSlot[]) => slots.find((s) => s.title.startsWith("(Autosave)"))?.title.replace(/^\(Autosave\)\s*/, "") ?? null;
  const slotCount = (slots: SaveSlot[]) => slots.filter((s) => s.name.startsWith("SARC")).length;

  function ask(s: SaveInfo) {
    pending = s;
    confirmOpen = true;
  }

  async function apply() {
    const s = pending;
    if (!s) return;
    busy = true;
    const v = await app.run(() => api.saveApply(s.id, build || null));
    busy = false;
    if (v) {
      view = v;
      toasts.show(`${s.id.startsWith("backup:") ? "Backup restored" : s.name} in ${where}. It loads the next time you play.`, "ok");
    }
  }

  async function chooseFolder() {
    const v = await app.run(() => api.chooseSaveDir(build || null));
    if (v) {
      view = v;
      await app.refreshStatus();
      if (v.custom) toasts.show("Every build now uses this save folder.", "ok");
    }
  }

  async function resetFolder() {
    const v = await app.run(() => api.resetSaveDir(build || null));
    if (v) {
      view = v;
      await app.refreshStatus();
      toasts.show("Each build uses its own save folder again. The shared saves were copied into each build.", "ok");
    }
  }

  const confirmBody = $derived.by(() => {
    const s = pending;
    if (!s) return "";
    const first = s.id.startsWith("backup:")
      ? `This puts the backup from ${dateTimeOfEpoch(s.at)} back in ${where}.`
      : s.kind === "full"
        ? `This replaces the saves in ${where} with “${s.name}”. Your game settings stay.`
        : `This puts “${s.name}” in ${where}, in ${slotCount(s.slots) === 1 ? "its one save slot" : "its save slots"}. Your other slots stay.`;
    return `${first} What is there now is copied to Your backups first, so you can go back.`;
  });
</script>

<div class="page-glow h-full overflow-y-auto">
  <div class="px-8 pt-8 pb-10 2xl:px-12">
    <div class="mb-6 flex items-end gap-4">
      <div class="flex-1">
        <h1 class="page-title">Saves</h1>
        <p class="mt-1 text-muted">Start from any point in the story. Using a save backs up what was there first.</p>
      </div>
    </div>

    <!-- Where saves go -->
    <section class="panel rise mb-8 grid grid-cols-[minmax(0,1fr)_minmax(0,1fr)] gap-6 p-5 max-lg:grid-cols-1">
      <div class="min-w-0">
        <p class="eyebrow mb-2">Where saves go</p>
        {#if shared}
          <p class="flex items-center gap-2 font-medium"><Users class="size-4 text-accent-strong" />One folder for every build</p>
          <p class="mt-1 truncate text-xs text-muted selectable" title={view?.custom}>{view?.custom}</p>
          <p class="mt-2 text-xs text-faint">Each build's save folder is linked to it when you press Play, so every build sees the same saves.</p>
          <div class="mt-4 flex flex-wrap gap-2">
            <Button size="sm" onclick={() => void app.run(() => api.openSaves(null))}><FolderOpen class="size-3.5" />Open</Button>
            <Button size="sm" variant="ghost" onclick={() => void chooseFolder()}><FolderInput class="size-3.5" />Change…</Button>
            <Button size="sm" variant="ghost" onclick={() => void resetFolder()}><RotateCcw class="size-3.5" />Use each build's own</Button>
          </div>
        {:else}
          <p class="flex items-center gap-2 font-medium"><Layers class="size-4 text-accent-strong" />Each build keeps its own saves</p>
          {#if app.installs.length}
            <div class="mt-3 flex flex-wrap items-center gap-2">
              <Select class="w-56" label="Build" bind:value={build} options={app.installs.map((i) => ({ value: i.id, label: i.name }))} />
              <Button size="sm" disabled={!build} onclick={() => void app.run(() => api.openSaves(build || null))}><FolderOpen class="size-3.5" />Open</Button>
            </div>
            <p class="mt-2 truncate text-xs text-faint selectable" title={view?.target}>{view?.target}</p>
          {:else}
            <p class="mt-1 text-xs text-muted">Install a build first, or pick one save folder for all builds.</p>
          {/if}
          <div class="mt-4">
            <Button size="sm" variant="ghost" onclick={() => void chooseFolder()}><FolderInput class="size-3.5" />Use one folder for all builds…</Button>
          </div>
        {/if}
      </div>

      <div class="min-w-0 border-line max-lg:border-t max-lg:pt-5 lg:border-l lg:pl-6">
        <p class="eyebrow mb-2">In it now</p>
        {#if !canUse}
          <p class="text-xs text-muted">Nothing picked yet.</p>
        {:else if view && slotCount(view.current) === 0}
          <p class="font-medium">No saves</p>
          <p class="mt-1 text-xs text-muted">The game starts a new story. Pick a save below to start further in.</p>
        {:else if view}
          {@const l = latest(view.current)}
          {#if l}<p class="font-medium">Last autosave: {l}</p>{/if}
          <p class="mt-1 text-xs text-muted">{slotCount(view.current)} save {slotCount(view.current) === 1 ? "slot" : "slots"}</p>
          <div class="mt-3 flex flex-wrap gap-1.5">
            {#each stories(view.current).slice(0, 10) as t (t)}<span class="rounded-md bg-surface-3 px-2 py-0.5 text-[11px] text-muted">{t}</span>{/each}
          </div>
        {/if}
      </div>
    </section>

    <!-- Built-in saves -->
    <div class="mb-3 flex items-baseline gap-3">
      <h2 class="eyebrow flex-1">Saves that come with the launcher</h2>
      {#if view}<span class="text-xs text-faint">{view.builtin.length} saves</span>{/if}
    </div>
    {#if view && view.builtin.length === 0}
      <Empty title="No saves in this launcher" body="This copy of the launcher was built without its saves." />
    {:else}
      <div class="mb-10 grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4">
        {#each view?.builtin ?? [] as s, k (s.id)}
          {@const list = stories(s.slots)}
          {@const l = latest(s.slots)}
          <article class="group panel lift rise flex flex-col overflow-hidden p-0! hover:border-line-strong" style="--i: {k + 1}">
            <div class="relative h-20 overflow-hidden">
              <Cover name={s.name} title class="absolute inset-0 transition-transform duration-700 ease-[var(--ease-out)] group-hover:scale-110" />
              <div class="absolute inset-0 bg-linear-to-t from-card via-card/80 to-black/45"></div>
              <span class="absolute top-3 left-3">
                {#if s.kind === "full"}<Badge>Whole save</Badge>{:else}<Badge tone="accent">Adds {slotCount(s.slots)} {slotCount(s.slots) === 1 ? "slot" : "slots"}</Badge>{/if}
              </span>
            </div>
            <div class="flex flex-1 flex-col gap-3 px-4 pt-1 pb-4">
              <div>
                <h3 class="font-display text-[18px] leading-tight font-bold tracking-wide uppercase">{s.name}</h3>
                <p class="mt-0.5 text-xs text-muted">{s.about}</p>
              </div>
              {#if l}<p class="text-xs"><span class="text-faint">Continues from</span> <span class="font-medium">{l}</span></p>{/if}
              <div class="flex flex-wrap gap-1.5">
                {#each list.slice(0, 5) as t (t)}<span class="rounded-md bg-surface-3 px-2 py-0.5 text-[11px] text-muted">{t}</span>{/each}
                {#if list.length > 5}<span class="rounded-md px-1 py-0.5 text-[11px] text-faint" title={list.slice(5).join(", ")}>+{list.length - 5} more</span>{/if}
              </div>
              <div class="mt-auto flex items-center gap-2 pt-1">
                <span class="flex-1 text-[11px] text-faint">{slotCount(s.slots)} {slotCount(s.slots) === 1 ? "slot" : "slots"} · {bytes(s.size)}</span>
                <Button size="sm" variant="primary" disabled={!canUse || busy} title={canUse ? undefined : "Install a build or pick a save folder first"} onclick={() => ask(s)}>
                  <Save class="size-3.5" />Use this save
                </Button>
              </div>
            </div>
          </article>
        {/each}
      </div>
    {/if}

    <!-- Backups -->
    <div class="mb-3 flex items-center gap-3">
      <h2 class="eyebrow flex-1">Your backups</h2>
      <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openSaves(null, "backups"))}><Archive class="size-3.5" />Open the backups folder</Button>
    </div>
    {#if !view?.backups.length}
      <Empty title="No backups yet" body="Each time you use a save, the saves that were there are kept here first." />
    {:else}
      <div class="panel flex flex-col divide-y divide-line p-0!">
        {#each view.backups as b (b.id)}
          {@const l = latest(b.slots)}
          <div class="flex items-center gap-4 px-4 py-3">
            <Check class="size-4 shrink-0 text-faint" />
            <div class="min-w-0 flex-1">
              <p class="truncate text-[13px] font-medium">{l ? `At ${l}` : `${slotCount(b.slots)} save slots`}</p>
              <p class="truncate text-xs text-faint">{dateTimeOfEpoch(b.at)} · from {b.name} · {slotCount(b.slots)} {slotCount(b.slots) === 1 ? "slot" : "slots"} · {bytes(b.size)}</p>
            </div>
            <Button size="sm" disabled={!canUse || busy} onclick={() => ask(b)}><RotateCcw class="size-3.5" />Restore</Button>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<Confirm
  bind:open={confirmOpen}
  title={pending?.id.startsWith("backup:") ? "Restore this backup?" : `Use “${pending?.name ?? ""}”?`}
  body={confirmBody}
  action={pending?.id.startsWith("backup:") ? "Restore" : "Use this save"}
  onConfirm={() => void apply()}
/>
