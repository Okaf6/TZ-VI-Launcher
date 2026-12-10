<script lang="ts">
  import { LifeBuoy, Sparkles, RefreshCw, ClipboardPaste, Gauge, Puzzle, Eraser, SlidersHorizontal, FolderOpen, Terminal, ShieldCheck, ChevronDown } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { RULES, explain, hexCode, larpOffset, type CrashAction, type CrashRule } from "$lib/services/crash";
  import { isLarp, shaderHeapMb } from "$lib/services/builds";
  import { ago, dateTimeOfEpoch } from "$lib/services/format";
  import type { CrashEntry } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";

  /** One thing that went wrong: from the build's crash logs or a session that crashed. */
  interface Found {
    id: string;
    time: number;
    from: string;
    title: string;
    text: string;
  }

  const build = $derived(app.selected?.id ?? "");
  const inst = $derived(app.installs.find((i) => i.id === build) ?? null);
  const larp = $derived(inst ? isLarp(inst) : false);

  let entries = $state<CrashEntry[] | null>(null);
  let loading = $state(false);
  let text = $state("");
  let results = $state<CrashRule[] | null>(null);
  let picked = $state<string | null>(null);
  let showRaw = $state(false);
  let clearOpen = $state(false);

  async function load() {
    if (!build) return;
    loading = true;
    entries = await app.run(() => api.crashReport(build));
    loading = false;
  }

  $effect(() => {
    void build;
    void changes.sessions;
    void load();
  });

  const found = $derived.by<Found[]>(() => {
    const list: Found[] = (entries ?? []).map((e, n) => ({ id: `log-${n}`, time: e.time, from: e.source === "larp" ? "Crash log" : "Game report", title: e.title, text: e.text }));
    for (const s of app.sessionsOf(build).filter((s) => s.ended_how === "crashed").slice(0, 12)) {
      const code = s.exit_code !== null ? hexCode(s.exit_code) : null;
      const mods = s.setup?.mods && s.setup.mods !== "no mods" ? s.setup.mods : "";
      const lines = [code ? `exit code ${code}` : "The game stopped without an exit code", mods ? `mods: ${mods}` : "", ...s.errors];
      const title = mods ? `${code ? `Stopped with ${code}` : "Stopped unexpectedly"}, ${mods} on` : code ? `Stopped with ${code}` : "Stopped unexpectedly";
      list.push({ id: `session-${s.started}`, time: s.ended, from: "Session", title, text: lines.filter(Boolean).join("\n") });
    }
    return list.sort((a, b) => b.time - a.time);
  });

  function run(t: string, id: string | null = null) {
    text = t;
    picked = id;
    results = explain(t);
    showRaw = false;
  }

  async function paste() {
    try {
      const t = await navigator.clipboard.readText();
      if (t.trim()) run(t);
      else toasts.show("The clipboard is empty.");
    } catch {
      toasts.show("The clipboard could not be read. Paste into the box with Ctrl+V.", "bad");
    }
  }

  const offset = $derived(larpOffset(text));

  const actionInfo: Record<CrashAction, { label: string; icon: typeof Gauge }> = {
    "nv-heap": { label: "Bigger NVIDIA shader cache", icon: Gauge },
    "no-mods": { label: "Play without mods", icon: Puzzle },
    "clear-shaders": { label: "Clear the shader cache", icon: Eraser },
    settings: { label: "Open the build's settings", icon: SlidersHorizontal },
    "game-folder": { label: "Check the game folder", icon: FolderOpen },
    console: { label: "Open the Console", icon: Terminal },
  };

  /** An action is offered only where it applies to the build picked. */
  function offered(a: CrashAction): boolean {
    if (!inst) return a === "game-folder" || a === "console";
    if (a === "nv-heap") return larp && (system.info?.gpu ?? "").toLowerCase().includes("nvidia");
    if (a === "clear-shaders") return larp;
    if (a === "no-mods") return larp || inst.mods.length > 0;
    return true;
  }

  async function act(a: CrashAction) {
    if (!inst) return;
    if (a === "nv-heap") {
      const mb = shaderHeapMb(system.info?.vram_gb);
      const ok = await app.run(() => api.nvProfile(inst.id, mb));
      if (ok !== null) toasts.show(`Windows asks for Administrator, then sets the shader heap to ${mb === 2048 ? "2 GB" : "1 GB"}.`, "ok");
    } else if (a === "no-mods") {
      await app.play(inst.id, true);
    } else if (a === "clear-shaders") {
      clearOpen = true;
    } else if (a === "settings") {
      app.openBuild(inst.id);
    } else if (a === "game-folder") {
      app.open("settings");
    } else {
      app.open("console");
    }
  }

  async function clearShaders() {
    if (!inst) return;
    const s = await app.run(() => api.shaderClear(inst.id));
    if (s) toasts.show("Shader cache cleared. The next start builds it again, so the first minutes may stutter.", "ok");
  }

  let refOpen = $state(false);
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <div class="mb-6 flex flex-wrap items-end gap-4">
    <div class="min-w-0 flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><LifeBuoy /></span>Crash helper</h1>
      <p class="mt-1 text-muted">{inst ? `${inst.name}. ` : ""}Pick a crash below or paste an exit code or a crash log: you get what it means and the usual fix.</p>
    </div>
    {#if app.installs.length}
      <Button variant="ghost" busy={loading} onclick={() => void load()} aria-label="Read the crash logs again"><RefreshCw class="size-3.5" /></Button>
    {/if}
  </div>

  <div class="grid grid-cols-[minmax(0,1fr)_360px] gap-5 max-xl:grid-cols-1">
    <div class="flex min-w-0 flex-col gap-4">
      <section class="panel stripe p-5 pl-6">
        <div class="mb-3 flex items-center gap-2">
          <h2 class="flex-1 section-title">Explain a crash</h2>
          <Button size="sm" variant="ghost" onclick={() => void paste()}><ClipboardPaste class="size-3.5" />Paste</Button>
        </div>
        <textarea
          bind:value={text}
          rows="6"
          spellcheck="false"
          placeholder={"0xC0000005, -1073741819, or a whole crash log:\nlarp: unhandled exception 0xc0000005 at larp-image-….dll+0x1119bd"}
          class="w-full resize-y rounded-md border border-line bg-black/30 px-3 py-2.5 font-mono text-[12px] leading-relaxed outline-none placeholder:text-faint focus:border-accent/55 selectable"
        ></textarea>
        <div class="mt-3 flex items-center gap-2">
          <Button variant="primary" disabled={!text.trim()} onclick={() => run(text, picked)}><Sparkles class="size-3.5" />Explain</Button>
          {#if text}<Button variant="ghost" onclick={() => ((text = ""), (results = null), (picked = null))}>Clear</Button>{/if}
          <span class="flex-1"></span>
          {#if offset}<span class="text-xs text-muted">Stopped at <span class="font-mono text-fg">{offset}</span> in larp's image</span>{/if}
        </div>
      </section>

      {#if results}
        {#if results.length}
          {#each results as r, k (r.id)}
            <section class="panel rise overflow-hidden p-0" style="--i: {k}">
              <div class="flex items-start gap-4 p-5">
                <span class="grid size-10 shrink-0 place-items-center rounded-lg {k === 0 ? 'bg-bad/14 text-bad' : 'bg-white/5 text-muted'}"><LifeBuoy class="size-5" /></span>
                <div class="min-w-0 flex-1">
                  <div class="flex flex-wrap items-center gap-2">
                    <p class="font-display text-[20px] leading-tight font-bold tracking-wide uppercase">{r.title}</p>
                    <Badge tone={k === 0 ? "bad" : "neutral"}><span class="font-mono">{r.code}</span></Badge>
                    {#if r.larp}<Badge tone="info">larp</Badge>{/if}
                    {#if k === 0 && results.length > 1}<Badge tone="accent">Most likely</Badge>{/if}
                  </div>
                  <p class="mt-1.5 text-[13px] text-muted">{r.means}</p>
                  <ol class="mt-3 flex flex-col gap-1.5">
                    {#each r.fix as f, n (n)}
                      <li class="flex gap-2.5 text-[13px]"><span class="num mt-px grid size-5 shrink-0 place-items-center rounded bg-white/6 text-[11px] text-accent-strong">{n + 1}</span><span>{f}</span></li>
                    {/each}
                  </ol>
                </div>
              </div>
              {#if r.actions?.some(offered)}
                <div class="flex flex-wrap gap-2 border-t border-line bg-black/20 px-5 py-3">
                  {#each r.actions.filter(offered) as a (a)}
                    {@const info = actionInfo[a]}
                    <Button size="sm" variant={a === r.actions.filter(offered)[0] ? "primary" : "secondary"} disabled={(a === "no-mods" || a === "clear-shaders") && !!app.running} onclick={() => void act(a)}>
                      <info.icon class="size-3.5" />{info.label}
                    </Button>
                  {/each}
                </div>
              {/if}
            </section>
          {/each}
        {:else}
          <section class="panel p-5">
            <p class="font-display text-[18px] font-bold tracking-wide uppercase">Nothing known matched</p>
            <p class="mt-1 text-[13px] text-muted">
              No code in there is one the helper knows. Look at the last lines of the log in the Console; if it repeats at the same spot, report it to the build with the log.
            </p>
            <div class="mt-3 flex gap-2">
              <Button size="sm" onclick={() => app.open("console")}><Terminal class="size-3.5" />Open the Console</Button>
              {#if inst}<Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(inst.id, "logs"))}><FolderOpen class="size-3.5" />Open its logs</Button>{/if}
            </div>
          </section>
        {/if}

        {#if picked && text}
          <button type="button" class="flex items-center gap-1.5 self-start text-xs text-muted hover:text-fg" onclick={() => (showRaw = !showRaw)}>
            <ChevronDown class="size-3.5 transition-transform {showRaw ? 'rotate-180' : ''}" />{showRaw ? "Hide" : "Show"} the whole entry
          </button>
          {#if showRaw}
            <pre class="panel max-h-80 overflow-auto p-4 font-mono text-[11.5px] leading-relaxed whitespace-pre-wrap text-muted selectable">{text}</pre>
          {/if}
        {/if}
      {/if}
    </div>

    <aside class="flex min-w-0 flex-col gap-4">
      <section class="panel p-0">
        <div class="flex items-center gap-2 border-b border-line px-4 py-3">
          <h2 class="flex-1 section-title">{inst ? `From ${inst.name}` : "From your builds"}</h2>
          <span class="text-xs text-faint tabular">{found.length}</span>
        </div>
        {#if !inst}
          <p class="px-4 py-4 text-[13px] text-muted">Install a build to see its crashes here.</p>
        {:else if entries === null && loading}
          <div class="flex flex-col gap-2 p-4">{#each [0, 1, 2] as n (n)}<div class="h-12 skeleton rounded-md"></div>{/each}</div>
        {:else if !found.length}
          <div class="flex flex-col items-center gap-2 px-4 py-8 text-center">
            <ShieldCheck class="size-7 text-ok" />
            <p class="text-[13px] font-semibold">No crashes recorded</p>
            <p class="text-xs text-muted">Crash logs and sessions that ended in a crash show up here.</p>
          </div>
        {:else}
          <div class="flex max-h-[560px] flex-col divide-y divide-line overflow-y-auto">
            {#each found as f (f.id)}
              {@const top = explain(f.text)[0]}
              <button type="button" class="flex flex-col gap-1 px-4 py-3 text-left transition-colors hover:bg-white/4 {picked === f.id ? 'bg-accent/8' : ''}" onclick={() => run(f.text, f.id)}>
                <span class="flex items-center gap-2">
                  <Badge tone={f.from === "Session" ? "neutral" : "bad"}>{f.from}</Badge>
                  <span class="flex-1 truncate text-[11px] text-faint" title={dateTimeOfEpoch(f.time)}>{f.time ? ago(f.time) : ""}</span>
                </span>
                <span class="line-clamp-2 font-mono text-[11.5px] text-muted">{f.title}</span>
                {#if top}<span class="text-[12px] font-semibold text-fg">→ {top.title}</span>{/if}
              </button>
            {/each}
          </div>
        {/if}
      </section>
      <p class="px-1 text-[11.5px] text-faint">Read from the build's own files on this PC. Nothing is sent anywhere.</p>
    </aside>
  </div>

  <button type="button" class="mt-8 mb-3 flex items-center gap-2 section-title hover:text-accent-strong" onclick={() => (refOpen = !refOpen)}>
    <ChevronDown class="size-4 transition-transform {refOpen ? 'rotate-180' : ''}" />Every code the helper knows ({RULES.length})
  </button>
  {#if refOpen}
    <div class="grid grid-cols-3 gap-3 max-xl:grid-cols-2 animate-fade-in">
      {#each RULES as r (r.id)}
        <button type="button" class="panel lift p-4 text-left" onclick={() => run(r.code)}>
          <p class="flex items-center gap-2"><span class="font-mono text-[11.5px] text-accent-strong">{r.code}</span>{#if r.larp}<Badge tone="info">larp</Badge>{/if}</p>
          <p class="mt-1 text-[13px] font-semibold">{r.title}</p>
          <p class="mt-1 line-clamp-2 text-[12px] text-muted">{r.means}</p>
        </button>
      {/each}
    </div>
  {/if}
</div>

<Confirm
  bind:open={clearOpen}
  title="Clear {inst?.name ?? ''}'s shader cache?"
  body="Deletes the pipelines larp kept in app\cache\pipelines. They cannot be brought back; the next start builds them again, so the first minutes stutter until it has."
  action="Clear"
  danger
  onConfirm={() => void clearShaders()}
/>
