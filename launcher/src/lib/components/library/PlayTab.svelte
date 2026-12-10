<!-- The selected build's Play tab: story, how it runs here, recent sessions, and the pages for it. -->
<script lang="ts">
  import { Puzzle, Save, Terminal, FolderOpen, Gauge, Trophy, ChevronRight, BookOpen, LifeBuoy, ScrollText } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { ago, nowSeconds, duration, num, dateTimeOfEpoch } from "$lib/services/format";
  import type { Install, LivePlay, SavesView, Session } from "$lib/types";
  import { CHAPTERS, chapterFill, currentStory, type StoryPlace } from "$lib/services/story";
  import { explain, hexCode } from "$lib/services/crash";
  import SessionSheet from "$lib/components/library/SessionSheet.svelte";

  interface Props {
    inst: Install;
    /** Switch this build's tab (Mods, and the rest live beside Play). */
    onTab: (tab: string) => void;
  }
  let { inst, onTab }: Props = $props();

  const now = nowSeconds();
  let saves = $state<SavesView | null>(null);
  let live = $state<LivePlay | null>(null);
  let opened = $state<Session | null>(null);

  const playing = $derived(app.running === inst.id);
  const history = $derived(app.sessionsOf(inst.id));
  const last = $derived(history[0] ?? null);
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
  const story = $derived.by((): { title: string; at: StoryPlace | null; slots: number } => {
    const found = currentStory(saves?.current ?? []);
    return { title: found.title, at: found.at, slots: (saves?.current ?? []).filter((s) => s.name.startsWith("SARC")).length };
  });
  const crashLine = $derived.by(() => {
    if (!last || last.ended_how !== "crashed" || playing) return null;
    const text = [last.exit_code !== null ? `exit code ${hexCode(last.exit_code)}` : "", ...last.errors].filter(Boolean).join("\n");
    const hit = explain(text)[0];
    const mods = last.setup?.mods && last.setup.mods !== "no mods" ? `, ${last.setup.mods} on` : "";
    return { title: `${hit?.title ?? "The game stopped"}${mods}`, means: hit?.means ?? "The run ended before the game closed it." };
  });
  const tone = (v: number | null | undefined) => (v == null ? "var(--text-faint)" : v >= 30 ? "var(--ok)" : v >= 24 ? "var(--warn)" : "var(--bad)");

  $effect(() => {
    const id = inst.id;
    void changes.saves;
    let live = true;
    void api.saves(id).then((v) => {
      if (live) saves = v;
    });
    return () => {
      live = false;
    };
  });

  $effect(() => {
    if (!playing) {
      live = null;
      return;
    }
    const id = inst.id;
    const poll = async () => {
      if (app.running !== id) return;
      live = await api.livePlay().catch(() => null);
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 2000);
    return () => window.clearInterval(timer);
  });

</script>

<div class="flex flex-col gap-4">
  {#if playing && live}
    <p class="panel flex flex-wrap items-center gap-x-4 gap-y-1 px-4 py-3 text-[12.5px]">
      <span class="font-bold tracking-[0.12em] uppercase {live.fps != null && live.fps < 20 ? 'text-bad' : 'text-ok'}">{live.fps != null && live.fps < 20 ? "Under 20" : "Live"}</span>
      <span>now <span class="num text-[18px]">{num(live.fps, 0)}</span></span>
      <span>avg <span class="num text-[18px]">{num(live.avg)}</span></span>
      <span>1% <span class="num text-[18px]">{num(live.low1)}</span></span>
    </p>
  {:else if crashLine}
    <button type="button" class="panel flex items-start gap-2 border-bad/40 px-4 py-3 text-left" onclick={() => (opened = last)}>
      <LifeBuoy class="mt-0.5 size-3.5 shrink-0 text-bad" />
      <span class="min-w-0">
        <span class="block text-[12.5px] font-semibold">{crashLine.title}</span>
        <span class="block truncate text-[11.5px] text-muted">{crashLine.means}</span>
      </span>
    </button>
  {/if}

  <div class="grid grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)] gap-4 max-lg:grid-cols-1">
    <section class="panel p-5">
      <p class="eyebrow flex items-center gap-2"><BookOpen class="size-3.5" />Story</p>
      {#if story.at}
        <div class="mt-2 flex items-end gap-4">
          <p class="min-w-0 flex-1 truncate font-display text-[30px] leading-none font-bold tracking-wide uppercase">{story.at.name}</p>
          {#if story.at.pct != null}
            <p class="num text-[36px] leading-none text-accent-strong">{story.at.pct}<span class="eyebrow ml-0.5">%</span></p>
          {/if}
        </div>
        <p class="mt-1.5 text-[12.5px] text-muted">Chapter {story.at.chapter} of 5{#if story.at.pct != null} · the save says {story.at.pct}%{:else} · mission {story.at.index} of {story.at.total}{/if}</p>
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
        <button type="button" class="flex items-center gap-1 font-semibold text-fg hover:text-accent-strong" title="Open the folder this build's save is in" onclick={() => void app.run(() => api.openSaves(inst.id))}><FolderOpen class="size-3.5" />Save folder</button>
        <button type="button" class="flex items-center gap-1 font-semibold text-fg hover:text-accent-strong" onclick={() => app.open("saves")}>Jump to a chapter<ChevronRight class="size-3.5" /></button>
      </div>
    </section>

    <section class="panel flex flex-col p-5">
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
      {#if perf.crashes}
        <p class="mt-2 text-[11px] text-bad">{perf.crashes} {perf.crashes === 1 ? "crash" : "crashes"} recorded</p>
      {/if}
    </section>

    <section class="panel self-start p-0">
      <div class="flex items-center px-4 pt-3.5 pb-2">
        <p class="eyebrow flex-1">Recent sessions</p>
        <button type="button" class="text-[11px] font-semibold text-muted hover:text-fg" onclick={() => app.open("sessions")}>All</button>
      </div>
      {#each history.slice(0, 4) as x (x.started)}
        <button type="button" onclick={() => (opened = x)} class="group flex w-full items-center gap-3 border-t border-line px-4 py-2.5 text-left hover:bg-white/3">
          <span class="h-6 w-1 shrink-0 rounded-sm" style:background={tone(x.fps.avg)}></span>
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[12.5px] font-semibold">{dateTimeOfEpoch(x.started)}</span>
            <span class="block text-[11px] text-faint">{duration(x.ended - x.started)} · {ago(now - x.ended)} · <span class={x.ended_how === "crashed" ? "text-bad" : ""}>{x.ended_how}</span></span>
          </span>
          <span class="num text-[20px]" style:color={tone(x.fps.avg)}>{num(x.fps.avg)}</span>
          <ChevronRight class="size-3.5 text-faint group-hover:text-fg" />
        </button>
      {:else}
        <p class="border-t border-line px-4 py-4 text-[12.5px] text-faint">No sessions yet.</p>
      {/each}
    </section>

    <section class="grid grid-cols-2 content-start gap-2 self-start">
      <button type="button" onclick={() => app.open("saves")} class="panel lift group flex items-center gap-3 px-3.5 py-3 text-left">
        <span class="grid size-8 shrink-0 place-items-center rounded-md border border-line bg-white/3 text-muted"><Save class="size-4" /></span>
        <span class="min-w-0"><span class="block font-display text-[15px] leading-tight font-bold tracking-wide uppercase">Saves</span><span class="block truncate text-[11px] text-faint">Chapters, import, export</span></span>
      </button>
      <button type="button" onclick={() => onTab("mods")} class="panel lift group flex items-center gap-3 px-3.5 py-3 text-left">
        <span class="grid size-8 shrink-0 place-items-center rounded-md border border-line bg-white/3 text-muted"><Puzzle class="size-4" /></span>
        <span class="min-w-0"><span class="block font-display text-[15px] leading-tight font-bold tracking-wide uppercase">Mods</span><span class="block truncate text-[11px] text-faint">{inst.mods.length} installed · profiles</span></span>
      </button>
      <button type="button" onclick={() => app.open("console")} class="panel lift group flex items-center gap-3 px-3.5 py-3 text-left">
        <span class="grid size-8 shrink-0 place-items-center rounded-md border border-line bg-white/3 text-muted"><Terminal class="size-4" /></span>
        <span class="min-w-0"><span class="block font-display text-[15px] leading-tight font-bold tracking-wide uppercase">Console</span><span class="block truncate text-[11px] text-faint">Game and mod logs</span></span>
      </button>
      <button type="button" onclick={() => app.open("crash")} class="panel lift group flex items-center gap-3 px-3.5 py-3 text-left">
        <span class="grid size-8 shrink-0 place-items-center rounded-md border border-line bg-white/3 text-muted"><LifeBuoy class="size-4" /></span>
        <span class="min-w-0"><span class="block font-display text-[15px] leading-tight font-bold tracking-wide uppercase">Crash helper</span><span class="block truncate text-[11px] text-faint">{perf.crashes ? `${perf.crashes} crashes to look at` : "Codes and fixes"}</span></span>
      </button>
      <button type="button" onclick={() => void app.run(() => api.openBuild(inst.id, "app"))} class="panel lift group flex items-center gap-3 px-3.5 py-3 text-left">
        <span class="grid size-8 shrink-0 place-items-center rounded-md border border-line bg-white/3 text-muted"><FolderOpen class="size-4" /></span>
        <span class="min-w-0"><span class="block font-display text-[15px] leading-tight font-bold tracking-wide uppercase">Folder</span><span class="block truncate text-[11px] text-faint">The build's files</span></span>
      </button>
      <button type="button" onclick={() => void app.showNotes(inst.id)} class="panel lift group flex items-center gap-3 px-3.5 py-3 text-left">
        <span class="grid size-8 shrink-0 place-items-center rounded-md border border-line bg-white/3 text-muted"><ScrollText class="size-4" /></span>
        <span class="min-w-0"><span class="block font-display text-[15px] leading-tight font-bold tracking-wide uppercase">Notes</span><span class="block truncate text-[11px] text-faint">{inst.version}</span></span>
      </button>
    </section>
  </div>
</div>

{#if opened}
  {#key opened.started}
    <SessionSheet s={opened} onClose={() => (opened = null)} />
  {/key}
{/if}
