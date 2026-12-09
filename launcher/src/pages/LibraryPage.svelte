<script lang="ts">
  import { Play, Square, Plus, ArrowUpCircle, FolderSearch, Puzzle, Save, Terminal, Settings2, FolderOpen, Gauge, Clock, Trophy, ChevronRight, BookOpen, Radar, LifeBuoy, ScrollText, PowerOff } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { ago, nowSeconds, duration, num, dateTimeOfEpoch } from "$lib/services/format";
  import type { Install, SavesView } from "$lib/types";
  import { installArt } from "$lib/stores/images.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { modeOf, scoreOf } from "$lib/services/portwatch";
  import { CHAPTERS, chapterFill, place, type StoryPlace } from "$lib/services/story";
  import Cover from "$lib/components/ui/Cover.svelte";
  import { isLarp } from "$lib/services/builds";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import SessionSheet from "$lib/components/library/SessionSheet.svelte";
  import type { Session } from "$lib/types";

  const now = nowSeconds();

  let picked = $state<string | null>(null);
  let saves = $state<SavesView | null>(null);

  $effect(() => {
    if (!portwatch.data && !portwatch.loading) void portwatch.load();
  });

  function lastPlayedId(): string | null {
    return app.sessions.find((s) => app.installs.some((i) => i.id === s.build))?.build ?? null;
  }

  /** The build on this page: the one picked, else the one running, else the last played. */
  const featured = $derived.by(() => {
    const id = picked ?? app.running ?? lastPlayedId() ?? app.selected?.id ?? null;
    return app.installs.find((i) => i.id === id) ?? app.installs[0] ?? null;
  });

  $effect(() => {
    const id = featured?.id;
    void changes.saves;
    if (!id) {
      saves = null;
      return;
    }
    let live = true;
    void api.saves(id).then((v) => {
      if (live) saves = v;
    });
    return () => {
      live = false;
    };
  });

  /** The current place in the story: the autosave, not older slots still sitting in the folder. */
  const story = $derived.by((): { title: string; at: StoryPlace | null; slots: number } => {
    const autos = (saves?.current ?? []).find((s) => s.title.startsWith("(Autosave)"));
    const title = autos?.title.replace(/^\(Autosave\)\s*/, "") ?? "";
    return {
      title,
      at: title ? place(title) : null,
      slots: (saves?.current ?? []).filter((s) => s.name.startsWith("SARC")).length,
    };
  });

  function scoreOfInstall(i: Install): number | null {
    const score = scoreOf(modeOf(portwatch.forInstall(i.id, i.repo)?.pw ?? null, portwatch.rt));
    return score === null ? null : Math.round(score);
  }

  const last = $derived(featured ? (app.sessionsOf(featured.id)[0] ?? null) : null);
  const history = $derived(featured ? app.sessionsOf(featured.id) : []);
  /** The newest 16 with a frame rate, oldest first, for the bars. */
  const bars = $derived(history.filter((x) => x.fps.avg !== null).slice(0, 16).reverse());
  const barTop = $derived(Math.max(60, ...bars.map((b) => b.fps.avg ?? 0)));
  const perf = $derived.by(() => {
    const withFps = history.filter((x) => x.fps.avg !== null);
    const avg = withFps.length ? withFps.reduce((a, x) => a + (x.fps.avg ?? 0), 0) / withFps.length : null;
    return {
      avg,
      best: withFps.reduce<number | null>((a, x) => Math.max(a ?? 0, x.fps.avg ?? 0), null),
      played: history.reduce((a, x) => a + Math.max(0, x.ended - x.started), 0),
      crashes: history.filter((x) => x.ended_how === "crashed").length,
    };
  });
  const tone = (v: number | null | undefined) => (v == null ? "var(--text-faint)" : v >= 30 ? "var(--ok)" : v >= 24 ? "var(--warn)" : "var(--bad)");
  let opened = $state<Session | null>(null);
  /** The last session's frame rate over time, as a small line. */
  const spark = $derived.by(() => {
    const pts = last?.fps.timeline ?? [];
    if (pts.length < 2) return "";
    const t0 = pts[0]?.[0] ?? 0;
    const span = Math.max(1, (pts[pts.length - 1]?.[0] ?? 1) - t0);
    const top = Math.max(60, ...pts.map((p) => p[1]));
    return pts.map((p, k) => `${k ? "L" : "M"}${(((p[0] - t0) / span) * 200).toFixed(1)},${(48 - (p[1] / top) * 48).toFixed(1)}`).join(" ");
  });
  const consoleName = $derived(featured ? ((featured.prefs.console || app.status?.config.console || "series-s") === "series-x" ? "Series X" : "Series S") : "");
  const shortcuts = $derived(
    featured
      ? [
          { icon: Save, l: "Saves", d: "Chapters, import, export", go: () => app.open("saves") },
          { icon: Puzzle, l: "Mods", d: `${featured.mods.length} installed · profiles`, go: () => app.openBuild(featured.id) },
          { icon: Terminal, l: "Console", d: "Game and mod logs", go: () => app.open("console") },
          { icon: LifeBuoy, l: "Crash helper", d: perf.crashes ? `${perf.crashes} crashes to look at` : "Codes and fixes", go: () => app.open("crash") },
          { icon: FolderOpen, l: "Folder", d: "The build's files", go: () => void app.run(() => api.openBuild(featured.id, "app")) },
          { icon: ScrollText, l: "Release notes", d: featured.version, go: () => void app.showNotes(featured.id) },
        ]
      : [],
  );
  const busyJobs = $derived(Object.entries(jobs.map).filter(([id, j]) => !j.finished && !id.startsWith("mod-")));
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-8 2xl:px-12">
  <div class="mb-5 flex items-end gap-4">
    <div class="min-w-0 flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Play /></span>Play</h1>
      <p class="mt-1.5 text-muted">
        {#if featured}
          {app.running === featured.id ? "In the game now." : last ? `Last played ${ago(now - last.ended)}.` : "Not played yet."}
        {:else}
          Nothing installed yet.
        {/if}
        {#if !app.status?.game_ok}<span class="text-warn"> The game folder is not picked yet.</span>{/if}
      </p>
    </div>
    {#if !app.status?.game_ok}
      <Button onclick={() => app.open("settings")}><FolderSearch class="size-4" />Pick the game folder</Button>
    {/if}
    <Button variant="secondary" onclick={() => app.open("builds")}><Plus class="size-4" />Get a build</Button>
  </div>

  {#if app.installs.length > 1}
    <div class="mb-4 flex gap-2 overflow-x-auto pb-1">
      {#each app.installs as i (i.id)}
        <button
          type="button"
          onclick={() => (picked = i.id)}
          class="flex shrink-0 items-center gap-2 rounded-lg border px-2 py-1.5 text-left transition-colors duration-200 {featured?.id === i.id ? 'border-accent/50 bg-accent/10' : 'border-line bg-card hover:border-line-strong'}"
        >
          <Cover name={i.name} art={installArt(i.id, i.repo)} class="size-7 rounded-md" />
          <span class="max-w-36 truncate text-[12px] font-semibold tracking-wide uppercase">{i.name}</span>
          {#if app.running === i.id}<span class="size-1.5 rounded-full bg-ok"></span>{/if}
        </button>
      {/each}
    </div>
  {/if}

  {#if busyJobs.length}
    <button type="button" class="panel mb-4 flex w-full items-center gap-3 px-4 py-3 text-left hover:border-line-strong" onclick={() => app.open("builds")}>
      <span class="size-2 animate-pulse rounded-full bg-accent"></span>
      <span class="flex-1">{busyJobs.map(([, j]) => j.text).join(" · ")}</span>
    </button>
  {/if}

  {#if !featured}
    <div class="panel grid flex-1 place-items-center px-8 text-center">
      <div class="max-w-md">
        <div class="mx-auto mb-5 grid size-14 place-items-center rounded-xl bg-accent-soft"><Plus class="size-6 text-accent-strong" /></div>
        <h2 class="section-title text-2xl">Install your first build</h2>
        <p class="mt-2 text-muted">Builds are other people's PC versions of the game. Pick one on the Builds page. The launcher downloads it, checks it, and starts it.</p>
        <Button variant="primary" size="lg" class="mt-6" onclick={() => app.open("builds")}>Browse builds</Button>
      </div>
    </div>
  {:else}
    <!-- The banner: the build's art, its name, and Play. -->
    <section class="play-hero rise relative mb-4 shrink-0 overflow-hidden rounded-xl border border-line" style="--i: 0">
      <Cover name={featured.name} art={installArt(featured.id, featured.repo)} title tileRight={last ? "calc(18rem + 5rem)" : "8%"} class="ken-burns absolute inset-0" />
      <div class="absolute inset-0 bg-linear-to-r from-black/90 via-black/55 to-black/5"></div>
      <div class="absolute inset-0 bg-linear-to-t from-black/80 via-transparent to-transparent"></div>

      <div class="relative flex h-full items-end gap-6 p-8">
        <div class="min-w-0 flex-1">
          <p class="eyebrow flex items-center gap-2 text-white/75!">
            <span class="size-1.5 rounded-full {app.running === featured.id ? 'live-dot bg-ok' : 'bg-accent-strong'}"></span>
            {app.running === featured.id ? "Playing now" : last ? "Jump back in" : "Ready to play"}
          </p>
          <h2 class="mt-2 max-w-[14ch] font-display text-[clamp(44px,6vw,84px)] leading-[0.86] font-bold tracking-wide text-white uppercase drop-shadow-[0_4px_30px_rgb(0_0_0/0.6)]">{featured.name}</h2>
          <div class="mt-4 flex flex-wrap items-center gap-2">
            <span class="glass-chip">{featured.version}</span>
            <span class="glass-chip">{consoleName}</span>
            {#if scoreOfInstall(featured) !== null}<span class="glass-chip"><Radar class="size-3" />PortWatch {scoreOfInstall(featured)}</span>{/if}
            <span class="glass-chip"><Puzzle class="size-3" />{featured.mods.length ? `${featured.mods.length} mods` : "No mods"}</span>
            {#if app.hasUpdate(featured.id)}<Badge tone="accent"><ArrowUpCircle class="size-3" />Update {app.updates[featured.id]?.latest}</Badge>{/if}
          </div>
          <div class="mt-6 flex items-center gap-2.5">
            {#if app.running === featured.id}
              <Button variant="danger" size="lg" class="h-13! min-w-44 text-[15px]" onclick={() => void app.stop()}><Square class="size-4" />Stop</Button>
            {:else}
              <Button variant="primary" size="lg" class="play-btn h-13! min-w-52 text-[16px]" busy={app.starting === featured.id} disabled={!!app.running} onclick={() => void app.play(featured.id)}>
                {#if app.starting !== featured.id}<Play class="size-5 fill-current" />{/if}Play
              </Button>
            {/if}
            {#if app.running !== featured.id && (featured.mods.length || isLarp(featured))}
              <Button size="lg" class="h-13! border-white/15! bg-black/40! text-white backdrop-blur-md hover:bg-black/60!" disabled={!!app.running} title="Starts with every mod off; they are back on when the game closes" onclick={() => void app.play(featured.id, true)}><PowerOff class="size-4" />No mods</Button>
            {/if}
            <Button size="lg" class="h-13! border-white/15! bg-black/40! text-white backdrop-blur-md hover:bg-black/60!" onclick={() => app.openBuild(featured.id)}><Settings2 class="size-4" />Build settings</Button>
          </div>
        </div>

        {#if last}
          <!-- The last session, on the art. -->
          <button type="button" onclick={() => (opened = last)} class="group hidden w-72 shrink-0 rounded-lg border border-white/12 bg-black/55 p-4 text-left backdrop-blur-md transition-colors hover:border-white/25 lg:block">
            <p class="eyebrow flex items-center text-white/60!"><span class="flex-1">Last session</span><ChevronRight class="size-3.5 transition-transform group-hover:translate-x-0.5" /></p>
            <div class="mt-2 flex items-end gap-3">
              <p class="num text-[44px] leading-none" style:color={tone(last.fps.avg)}>{num(last.fps.avg)}</p>
              <p class="eyebrow mb-1">fps avg</p>
              <span class="flex-1"></span>
              <p class="mb-1 text-right text-[11px] text-white/60 tabular">1% {num(last.fps.low1)}<br />5% {num(last.fps.low5)}</p>
            </div>
            {#if spark}
              <svg viewBox="0 0 200 48" preserveAspectRatio="none" class="mt-3 h-10 w-full">
                <line x1="0" x2="200" y1={48 - (30 / Math.max(60, ...(last.fps.timeline ?? []).map((p) => p[1]))) * 48} y2={48 - (30 / Math.max(60, ...(last.fps.timeline ?? []).map((p) => p[1]))) * 48} stroke="var(--warn)" stroke-dasharray="3 4" stroke-width="1" vector-effect="non-scaling-stroke" opacity="0.6" />
                <path d={spark} fill="none" stroke="var(--accent-strong)" stroke-width="1.5" vector-effect="non-scaling-stroke" />
              </svg>
            {/if}
            <p class="mt-2 flex items-center gap-1.5 text-[11px] text-white/60"><Clock class="size-3" />{duration(last.ended - last.started)} · {ago(now - last.ended)} · <span class={last.ended_how === "crashed" ? "text-bad" : ""}>{last.ended_how}</span></p>
          </button>
        {/if}
      </div>
    </section>

    <div class="grid min-h-0 grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] gap-4 max-lg:grid-cols-1">
      <!-- Where the story stands. -->
      <section class="panel rise p-5" style="--i: 1">
        <p class="eyebrow flex items-center gap-2"><BookOpen class="size-3.5" />Story</p>
        {#if story.at}
          <div class="mt-2 flex items-end gap-4">
            <p class="min-w-0 flex-1 truncate font-display text-[30px] leading-none font-bold tracking-wide uppercase">{story.at.name}</p>
            <p class="num text-[36px] leading-none text-accent-strong">{story.at.pct}<span class="eyebrow ml-0.5">%</span></p>
          </div>
          <p class="mt-1.5 text-[12.5px] text-muted">Chapter {story.at.chapter} of 5 · mission {story.at.index} of {story.at.total}</p>
        {:else}
          <p class="mt-2 font-display text-[30px] leading-none font-bold tracking-wide uppercase">{story.title || "No story yet"}</p>
          <p class="mt-1.5 text-[12.5px] text-muted">{story.title ? `This autosave is not one of the ${CHAPTERS.reduce((a, c) => a + c.count, 0)} story missions.` : "Play, and the autosave marks where you are in the five chapters."}</p>
        {/if}
        <div class="mt-5 grid grid-cols-5 gap-2">
          {#each CHAPTERS as c (c.n)}
            {@const fill = chapterFill(c.n, story.at)}
            {@const here = story.at?.chapter === c.n}
            <div class="rounded-md border px-2.5 py-2 {here ? 'border-accent/50 bg-accent/8' : 'border-line bg-white/2'}">
              <div class="flex items-baseline">
                <p class="num flex-1 text-[18px] leading-none {here ? 'text-fg' : fill === 100 ? 'text-ok' : 'text-faint'}">CH {c.n}</p>
                <p class="text-[10px] text-faint tabular">{c.count}</p>
              </div>
              <div class="mt-2 h-1 overflow-hidden rounded-sm bg-white/8">
                <div class="h-full {fill === 100 ? 'bg-ok' : 'bg-accent'} transition-[width] duration-700" style:width="{fill}%"></div>
              </div>
            </div>
          {/each}
        </div>
        <div class="mt-4 flex items-center gap-2 text-[12px] text-muted">
          <Save class="size-3.5" />{story.slots} save {story.slots === 1 ? "slot" : "slots"}
          <span class="flex-1"></span>
          <button type="button" class="flex items-center gap-1 font-semibold text-fg hover:text-accent-strong" onclick={() => app.open("saves")}>Jump to a chapter<ChevronRight class="size-3.5" /></button>
        </div>
      </section>

      <!-- How it runs here. -->
      <section class="panel rise flex flex-col p-5" style="--i: 2">
        <p class="eyebrow flex items-center gap-2"><Gauge class="size-3.5" />Performance here</p>
        <div class="mt-2 grid grid-cols-3 gap-3">
          <div><p class="num text-[30px] leading-none" style:color={tone(perf.avg)}>{num(perf.avg)}</p><p class="eyebrow mt-1">avg fps</p></div>
          <div><p class="num text-[30px] leading-none" style:color={tone(perf.best)}>{num(perf.best)}</p><p class="eyebrow mt-1 flex items-center gap-1"><Trophy class="size-3" />best</p></div>
          <div><p class="num text-[30px] leading-none">{perf.played ? duration(perf.played) : "—"}</p><p class="eyebrow mt-1">played</p></div>
        </div>
        {#if bars.length}
          <div class="relative mt-4 flex h-20 flex-1 items-end gap-1.5" title="Average fps of each session, oldest to newest. The line is 30.">
            <div class="pointer-events-none absolute inset-x-0 border-t border-dashed border-warn/50" style:bottom="{(30 / barTop) * 100}%"></div>
            {#each bars as b, k (b.started)}
              <button
                type="button"
                class="grow-y relative max-w-7 flex-1 rounded-t-sm opacity-85 transition-opacity hover:opacity-100"
                style="--i: {k}; background: {tone(b.fps.avg)}; height: {Math.max(4, ((b.fps.avg ?? 0) / barTop) * 100)}%"
                title="{num(b.fps.avg)} fps · {dateTimeOfEpoch(b.started)}"
                aria-label="Session of {dateTimeOfEpoch(b.started)}"
                onclick={() => (opened = b)}
              ></button>
            {/each}
          </div>
        {:else}
          <p class="mt-4 grid flex-1 place-items-center rounded-md border border-dashed border-line py-6 text-[12.5px] text-faint">Play once and the frame rate shows here.</p>
        {/if}
        {#if perf.crashes}<p class="mt-2 text-[11px] text-bad">{perf.crashes} {perf.crashes === 1 ? "crash" : "crashes"} recorded</p>{/if}
      </section>

      <!-- Recent sessions. -->
      <section class="panel rise self-start p-0" style="--i: 3">
        <div class="flex items-center px-4 pt-3.5 pb-2">
          <p class="eyebrow flex-1">Recent sessions</p>
          <button type="button" class="text-[11px] font-semibold text-muted hover:text-fg" onclick={() => app.open("sessions")}>All</button>
        </div>
        {#each history.slice(0, 3) as x (x.started)}
          <button type="button" onclick={() => (opened = x)} class="group flex w-full items-center gap-3 border-t border-line px-4 py-2.5 text-left hover:bg-white/3">
            <span class="h-6 w-1 shrink-0 rounded-sm" style:background={tone(x.fps.avg)}></span>
            <span class="min-w-0 flex-1">
              <span class="block truncate text-[12.5px] font-semibold">{dateTimeOfEpoch(x.started)}</span>
              <span class="block text-[11px] text-faint">{duration(x.ended - x.started)} · <span class={x.ended_how === "crashed" ? "text-bad" : ""}>{x.ended_how}</span></span>
            </span>
            <span class="num text-[20px]" style:color={tone(x.fps.avg)}>{num(x.fps.avg)}</span>
            <ChevronRight class="size-3.5 text-faint group-hover:text-fg" />
          </button>
        {:else}
          <p class="border-t border-line px-4 py-4 text-[12.5px] text-faint">No sessions yet.</p>
        {/each}
      </section>
      <!-- Shortcuts. -->
      <section class="rise grid grid-cols-2 content-start gap-2 self-start" style="--i: 4">
        {#each shortcuts as q (q.l)}
          <button type="button" onclick={q.go} class="panel lift group flex items-center gap-3 px-3.5 py-3 text-left">
            <span class="grid size-8 shrink-0 place-items-center rounded-md border border-line bg-white/3 text-muted transition-colors group-hover:border-accent/50 group-hover:text-accent-strong"><q.icon class="size-4" /></span>
            <span class="min-w-0">
              <span class="block font-display text-[15px] leading-tight font-bold tracking-wide uppercase">{q.l}</span>
              <span class="block truncate text-[11px] text-faint">{q.d}</span>
            </span>
          </button>
        {/each}
      </section>
    </div>
  {/if}
</div>

{#if opened}
  {#key opened.started}
    <SessionSheet s={opened} onClose={() => (opened = null)} />
  {/key}
{/if}

<style>
  .play-hero {
    height: clamp(320px, 46vh, 460px);
  }
  /* The Play button: a soft light of the accent around it. */
  :global(.play-btn:not(:disabled)) {
    box-shadow: 0 10px 34px -10px color-mix(in oklab, var(--accent) 85%, transparent);
  }
</style>
