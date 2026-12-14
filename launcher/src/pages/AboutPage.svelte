<script lang="ts">
  import { ExternalLink, Info, LayoutList, Puzzle, Save, Trophy, History, Terminal, Radar, FolderOpen, RefreshCw, ShieldCheck, ArrowUpCircle, CircleCheck, ScrollText, LifeBuoy, CircleHelp, ChevronDown } from "@lucide/svelte";
  import type { Component } from "svelte";
  import { api } from "$lib/api/commands";
  import { app, type Route } from "$lib/stores/app.svelte";
  import { dateOf, duration } from "$lib/services/format";
  import type { ReleaseNote } from "$lib/types";
  import Markdown from "$lib/components/ui/Markdown.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import GithubMark from "$lib/components/ui/GithubMark.svelte";

  const repo = "https://github.com/Okaf6/TZ-VI-Launcher";
  const built = ["Rust", "Tauri 2", "Svelte 5", "TypeScript", "Vite", "Tailwind CSS 4", "Bits UI", "Lucide"];

  const played = $derived(app.sessions.reduce((a, s) => a + Math.max(0, s.ended - s.started), 0));
  const mods = $derived(app.installs.reduce((a, i) => a + i.mods.length, 0));
  const stats = $derived([
    { l: "Builds installed", v: String(app.installs.length) },
    { l: "Mods installed", v: String(mods) },
    { l: "Sessions recorded", v: String(app.sessions.length) },
    { l: "Time played", v: played ? duration(played) : "—" },
  ]);

  const parts: { route: Route; icon: Component; title: string; body: string }[] = [
    { route: "builds", icon: LayoutList, title: "Builds", body: "PortWatch's ranked builds. Installs from each one's own GitHub releases, or builds it from source." },
    { route: "mods", icon: Puzzle, title: "Mods", body: "PortWatch's mods list, installed into a build from the mod's own release, checked by sha256." },
    { route: "saves", icon: Save, title: "Saves", body: "Ready saves at chapter starts and story points, with a backup before every change." },
    { route: "awards", icon: Trophy, title: "Achievements", body: "Gamerscore and the unlock list, read from the story save on this PC." },
    { route: "sessions", icon: History, title: "Sessions", body: "Every play: average fps, 1 % and 5 % lows, length and how it ended." },
    { route: "console", icon: Terminal, title: "Console", body: "The game's log and your mods' logs, coloured, live while it runs." },
    { route: "crash", icon: LifeBuoy, title: "Crash helper", body: "An exit code or crash log, explained, with the usual fix one click away." },
    { route: "help", icon: CircleHelp, title: "Help", body: "Controller and PC fixes that apply to every PortWatch build, including a dead XInput slot." },
    { route: "portwatch", icon: Radar, title: "PortWatch", body: "Players' scores, frame rates and crash reports, for every build." },
  ];

  let checking = $state(false);
  async function check() {
    checking = true;
    await app.checkLauncher();
    checking = false;
  }
  const up = $derived(app.launcherUpdate);

  let notesOpen = $state(false);
  let notes = $state<ReleaseNote[]>([]);
  let notesLoading = $state(false);
  let notesFailed = $state("");
  let notesAt = $state(0);
  let notesLoaded = false;

  function minor(tag: string): string {
    const m = tag.replace(/^v/i, "").match(/^(\d+\.\d+)/);
    return m?.[1] ?? "Other";
  }
  const noteGroups = $derived.by(() => {
    const order: string[] = [];
    const map = new Map<string, ReleaseNote[]>();
    for (const n of notes) {
      const g = minor(n.tag);
      if (!map.has(g)) {
        map.set(g, []);
        order.push(g);
      }
      map.get(g)?.push(n);
    }
    return order.map((g) => ({ label: g, items: map.get(g) ?? [] }));
  });
  const note = $derived(notes[notesAt] ?? null);

  async function loadNotes(force = false) {
    notesLoading = true;
    notesFailed = "";
    const list = await api.releaseNotes(null, force).catch((e: unknown) => {
      notesFailed = e instanceof Error ? e.message : "GitHub did not answer";
      return [] as ReleaseNote[];
    });
    notes = list;
    if (notesAt >= list.length) notesAt = 0;
    notesLoaded = true;
    notesLoading = false;
  }

  function openNotes() {
    notesOpen = true;
    if (!notesLoaded) void loadNotes();
    queueMicrotask(() => document.querySelector("[data-jump='release-notes']")?.scrollIntoView({ block: "center" }));
  }

  $effect(() => {
    if (!app.notesAsk) return;
    app.notesAsk = false;
    openNotes();
  });
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Info /></span>About</h1>
  <p class="mt-1 mb-6 text-muted">What this launcher is, what it keeps on your PC, and who it builds on.</p>

  <!-- The banner: logo, name, version and where updates stand. -->
  <section class="panel stripe rise relative mb-5 overflow-hidden p-0" style="--i: 0">
    <div class="about-grid pointer-events-none absolute inset-0" aria-hidden="true"></div>
    <div class="relative flex flex-wrap items-center gap-6 p-7 pl-8">
      <img src="/app.ico" alt="" class="size-20 rounded-xl ring-1 ring-white/10" />
      <div class="min-w-0 flex-1">
        <p class="eyebrow">Windows launcher</p>
        <p class="mt-1 font-display text-[44px] leading-[0.95] font-bold tracking-wide uppercase">TZ-VI <span class="text-accent-strong">Launcher</span></p>
        <p class="mt-2 max-w-xl text-[13px] text-muted">Installs, starts and keeps up to date the PC builds players rank on PortWatch, with their mods, saves and settings in one window.</p>
      </div>
      <div class="flex flex-col items-end gap-2">
        <p class="eyebrow">Version</p>
        <p class="num text-[56px] leading-none">{app.status?.version ?? "—"}</p>
        {#if up?.available}
          <button type="button" class="flex items-center gap-1.5 rounded-md border border-accent/40 bg-accent-soft px-2 py-1 text-[10.5px] font-bold tracking-[0.1em] text-accent-strong uppercase" onclick={() => app.open("settings")}>
            <ArrowUpCircle class="size-3.5" />{up.tag} is out
          </button>
        {:else if up?.checked}
          <span class="flex items-center gap-1.5 rounded-md border border-ok/30 bg-ok/10 px-2 py-1 text-[10.5px] font-bold tracking-[0.1em] text-ok uppercase"><CircleCheck class="size-3.5" />Up to date</span>
        {/if}
      </div>
    </div>
    <div class="relative flex flex-wrap items-center gap-2 border-t border-line bg-black/20 px-8 py-3">
      <Button size="sm" onclick={() => void app.run(() => api.openUrl(repo))}><GithubMark />GitHub</Button>
      <Button size="sm" variant="ghost" onclick={() => (notesOpen ? (notesOpen = false) : openNotes())}><ScrollText class="size-3.5" />Release notes</Button>
      <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl(`${repo}/releases`))}>Releases<ExternalLink class="size-3" /></Button>
      <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl(`${repo}/issues`))}>Report a problem<ExternalLink class="size-3" /></Button>
      <span class="flex-1"></span>
      <Button size="sm" variant="ghost" busy={checking} onclick={() => void check()}><RefreshCw class="size-3.5" />Check for updates</Button>
    </div>
  </section>

  <section class="panel mb-5 overflow-hidden" data-jump="release-notes">
    <button type="button" class="flex w-full items-center gap-3 px-5 py-4 text-left" aria-expanded={notesOpen} onclick={() => (notesOpen ? (notesOpen = false) : openNotes())}>
      <ScrollText class="size-4 text-muted" />
      <span class="min-w-0 flex-1">
        <span class="block font-display text-[18px] leading-tight font-bold tracking-wide uppercase">Release notes</span>
        <span class="mt-0.5 block text-[12.5px] text-muted">What changed in each version of the launcher.</span>
      </span>
      <ChevronDown class="size-4 text-muted transition-transform duration-200 {notesOpen ? 'rotate-180' : ''}" />
    </button>
    {#if notesOpen}
      <div class="border-t border-line px-5 py-4">
        {#if notesFailed && notes.length === 0}
          <p class="text-[13px] text-bad">{notesFailed}</p>
          <Button class="mt-3" size="sm" onclick={() => void loadNotes(true)}>Try again</Button>
        {:else if notesLoading && notes.length === 0}
          <div class="h-24 skeleton rounded-md"></div>
        {:else if notes.length === 0}
          <p class="text-[13px] text-muted">No releases were found.</p>
        {:else}
          <div class="flex flex-col gap-4 lg:flex-row">
            <div class="flex shrink-0 gap-1 overflow-x-auto lg:w-48 lg:flex-col lg:overflow-y-auto lg:max-h-80">
              {#each noteGroups as g (g.label)}
                <p class="hidden px-2 pt-2 text-[11px] text-faint lg:block">{g.label}</p>
                {#each g.items as n (n.key)}
                  {@const i = notes.indexOf(n)}
                  <button type="button" class="flex shrink-0 items-center gap-2 rounded-md px-2.5 py-1.5 text-left lg:w-full {i === notesAt ? 'bg-white/6 text-fg' : 'text-muted hover:bg-white/4 hover:text-fg'}" onclick={() => (notesAt = i)}>
                    <span class="min-w-0 flex-1 truncate text-[13px] font-medium">{n.tag}</span>
                    {#if i === 0}<Badge tone="accent">Latest</Badge>{/if}
                    {#if n.installed}<Badge tone="ok">Installed</Badge>{/if}
                  </button>
                {/each}
              {/each}
            </div>
            {#if note}
              <div class="min-w-0 flex-1 lg:max-h-80 lg:overflow-y-auto">
                <div class="flex flex-wrap items-center gap-2">
                  <p class="font-display text-[22px] leading-none font-bold">{note.tag}</p>
                  <Button size="sm" variant="ghost" busy={notesLoading} onclick={() => void loadNotes(true)}><RefreshCw class="size-3.5" /></Button>
                  {#if note.url}<Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl(note.url))}>On GitHub<ExternalLink class="size-3" /></Button>{/if}
                </div>
                <p class="mt-1 text-[11px] text-faint">{note.published ? dateOf(note.published) : "Undated"}</p>
                <div class="mt-3">
                  {#if note.body.trim()}<Markdown text={note.body} />{:else}<p class="text-[13px] text-muted">This release has no notes.</p>{/if}
                </div>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/if}
  </section>

  <!-- Your numbers. -->
  <div class="mb-8 grid grid-cols-4 gap-3 max-lg:grid-cols-2">
    {#each stats as s, k (s.l)}
      <div class="stat-tile rise" style="--i: {k + 1}">
        <p class="eyebrow">{s.l}</p>
        <p class="num mt-1.5 text-[32px] leading-none">{s.v}</p>
      </div>
    {/each}
  </div>

  <h2 class="section-title mb-3">What it does</h2>
  <div class="mb-8 grid grid-cols-3 gap-3 max-xl:grid-cols-2">
    {#each parts as p, k (p.route)}
      <button type="button" class="panel lift rise group flex items-start gap-3.5 p-4 text-left" style="--i: {k + 5}" onclick={() => app.open(p.route)}>
        <span class="grid size-9 shrink-0 place-items-center rounded-md border border-line bg-white/3 text-muted transition-colors group-hover:border-accent/50 group-hover:text-accent-strong"><p.icon class="size-4" /></span>
        <span class="min-w-0">
          <span class="block font-display text-[18px] leading-tight font-bold tracking-wide uppercase">{p.title}</span>
          <span class="mt-1 block text-[12.5px] text-muted">{p.body}</span>
        </span>
      </button>
    {/each}
  </div>

  <div class="grid grid-cols-2 gap-3 max-lg:grid-cols-1">
    <section class="panel rise p-5" style="--i: 12">
      <h2 class="section-title flex items-center gap-2"><ShieldCheck class="size-4 text-ok" />On your PC</h2>
      <ul class="mt-3 flex flex-col gap-2 text-[12.5px] text-muted">
        <li>Builds, settings, sessions and caches stay in one folder. Nothing is sent anywhere, crash reports included.</li>
        <li>Files come only from a build's or mod's own releases and are checked against the published sha256.</li>
        <li>Flagged and taken-down projects are never offered.</li>
      </ul>
      <div class="mt-4 flex items-center gap-2 rounded-md border border-line bg-black/25 px-3 py-2">
        <span class="min-w-0 flex-1 truncate font-mono text-[11.5px] text-muted selectable">{app.status?.root ?? ""}</span>
        <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openRoot())}><FolderOpen class="size-3.5" />Open</Button>
      </div>
    </section>

    <section class="panel rise p-5" style="--i: 13">
      <h2 class="section-title">Credits</h2>
      <p class="mt-3 text-[12.5px] text-muted">
        The builds belong to their own authors; the launcher only fetches and starts them. Scores and reports come from
        <button type="button" class="text-fg underline decoration-white/25 underline-offset-2 hover:text-accent-strong" onclick={() => void app.run(() => api.openUrl("https://portwatch-vi.xyz/"))}>PortWatch</button>
        and its players.
      </p>
      <p class="mt-4 eyebrow">Made with</p>
      <div class="mt-2 flex flex-wrap gap-1.5">
        {#each built as name (name)}
          <span class="rounded border border-line bg-white/3 px-2 py-0.5 text-[11px] font-semibold text-muted">{name}</span>
        {/each}
      </div>
      <p class="mt-4 text-[11.5px] text-faint">Windows · GPL-3.0</p>
    </section>
  </div>
</div>

<style>
  /* A faint grid behind the banner, fading out to the right. */
  .about-grid {
    background-image:
      linear-gradient(rgb(255 255 255 / 0.035) 1px, transparent 1px),
      linear-gradient(90deg, rgb(255 255 255 / 0.035) 1px, transparent 1px);
    background-size: 28px 28px;
    mask-image: linear-gradient(90deg, black, transparent 75%);
  }
</style>
