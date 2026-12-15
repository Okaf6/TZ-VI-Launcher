<!-- The selected build's Play tab: story, how it runs here, recent sessions, and the pages for it. -->
<script lang="ts">
  import { FolderOpen, ChevronRight, LifeBuoy } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { nowSeconds, duration, num, dateTimeOfEpoch } from "$lib/services/format";
  import type { Install, LivePlay, SavesView, Session } from "$lib/types";
  import { CHAPTERS, chapterFill, currentStory, type StoryPlace } from "$lib/services/story";
  import { isRevive, vodkaOrLarp } from "$lib/services/builds";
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
  const story = $derived.by((): { title: string; at: StoryPlace | null; slots: number; pct: number | null } => {
    const found = currentStory(saves?.current ?? []);
    return { title: found.title, at: found.at, slots: (saves?.current ?? []).filter((s) => s.name.startsWith("SARC")).length, pct: found.pct };
  });
  const storyPct = $derived(story.pct ?? story.at?.pct ?? null);
  /** 58.4 stays one decimal. A published whole number stays whole. */
  const storyLabel = $derived.by(() => {
    if (storyPct == null) return "—";
    const rounded = Math.round(storyPct * 10) / 10;
    return Number.isInteger(rounded) ? `${rounded}%` : `${rounded.toFixed(1)}%`;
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

<div class="flex flex-col gap-3">
  <div class="flex min-w-0 flex-col gap-3">
    {#if playing && live}
      <p class="panel flex flex-wrap items-center gap-x-5 gap-y-1 px-4 py-3 text-[13px]">
        <span class="font-semibold {live.fps != null && live.fps < 20 ? 'text-bad' : 'text-ok'}">{live.fps != null && live.fps < 20 ? "Under 20" : "Live"}</span>
        <span class="text-muted">Now <span class="ml-1 font-semibold text-fg tabular">{num(live.fps, 0)}</span></span>
        <span class="text-muted">Average <span class="ml-1 font-semibold text-fg tabular">{num(live.avg)}</span></span>
        <span class="text-muted">1% low <span class="ml-1 font-semibold text-fg tabular">{num(live.low1)}</span></span>
      </p>
    {:else if crashLine}
      <button type="button" class="panel flex items-start gap-2 border-bad/40 px-4 py-3 text-left" onclick={() => (opened = last)}>
        <LifeBuoy class="mt-0.5 size-3.5 shrink-0 text-bad" />
        <span class="min-w-0">
          <span class="block text-[13px] font-medium">{crashLine.title}</span>
          <span class="block truncate text-[12px] text-muted">{crashLine.means}</span>
        </span>
      </button>
    {/if}

    <section class="panel p-4">
      <div class="flex items-start justify-between gap-4">
        <div class="min-w-0">
          <p class="text-[12px] text-muted">Story</p>
          <p class="mt-1 truncate text-[15px] font-medium">{story.at?.name ?? (story.title || "No story yet")}</p>
          <p class="mt-0.5 text-[12px] text-faint">{story.at ? `Chapter ${story.at.chapter} of 5` : "Read from the latest save."}</p>
        </div>
        <p class="text-[28px] leading-none font-semibold tabular">{storyLabel}</p>
      </div>
      <div class="mt-4 flex flex-col gap-2.5">
        {#each CHAPTERS as c (c.n)}
          {@const fill = chapterFill(c.n, story.at, story.pct)}
          <div class="grid grid-cols-[4.5rem_minmax(0,1fr)_2.25rem] items-center gap-3">
            <span class="text-[12px] text-muted">Chapter {c.n}</span>
            <span class="h-1.5 overflow-hidden rounded-full bg-white/8">
              <span class="block h-full rounded-full {fill === 100 ? 'bg-ok' : 'bg-fg/70'}" style:width="{fill}%"></span>
            </span>
            <span class="text-right text-[12px] text-faint tabular">{fill}%</span>
          </div>
        {/each}
      </div>
    </section>

    <section class="panel p-0">
      <div class="flex items-center gap-3 px-4 py-3">
        <p class="flex-1 text-[13px] font-medium">Recent sessions</p>
        <button type="button" class="text-[12px] text-muted hover:text-fg" onclick={() => app.open("sessions")}>All sessions</button>
      </div>
      {#each history.slice(0, 8) as x (x.started)}
        <button type="button" onclick={() => (opened = x)} class="group flex w-full items-center gap-3 border-t border-line px-4 py-2.5 text-left hover:bg-white/4">
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[13px]">{dateTimeOfEpoch(x.started)}</span>
            <span class="block truncate text-[11px] text-faint">{duration(x.ended - x.started)} · <span class={x.ended_how === "crashed" ? "text-bad" : ""}>{x.ended_how}</span></span>
          </span>
          <span class="text-[13px] font-medium tabular" style:color={tone(x.fps.avg)}>{num(x.fps.avg)}</span>
          <ChevronRight class="size-3.5 text-faint group-hover:text-fg" />
        </button>
      {:else}
        <p class="border-t border-line px-4 py-8 text-center text-[13px] text-faint">No sessions yet. Play, and each run shows up here with its frame rate.</p>
      {/each}
    </section>
  </div>

  <aside class="flex flex-col gap-4">
    <section class="panel p-4">
      <div class="flex items-baseline justify-between gap-2">
        <p class="text-[13px] font-medium">Last run</p>
        {#if last}
          <button type="button" class="text-[12px] text-muted hover:text-fg" onclick={() => (opened = last)}>Open</button>
        {/if}
      </div>
      {#if last}
        <p class="mt-1 text-[12px] text-faint">{dateTimeOfEpoch(last.started)} · {duration(last.ended - last.started)}</p>
        <div class="mt-4 grid grid-cols-2 gap-3">
          {#each [
            { l: "Average", v: last.fps.avg },
            { l: "Median", v: last.fps.median },
            { l: "1% low", v: last.fps.low1 },
            { l: "5% low", v: last.fps.low5 },
          ] as s (s.l)}
            <div class="rounded-lg bg-white/4 px-3 py-2.5">
              <p class="text-[18px] leading-none font-semibold tabular" style:color={tone(s.v)}>{num(s.v)}</p>
              <p class="mt-1.5 text-[11px] text-faint">{s.l}</p>
            </div>
          {/each}
        </div>
        {#if last.setup?.mods}
          <p class="mt-3 truncate text-[12px] text-muted">{last.setup.mods === "no mods" ? "Mods were off" : last.setup.mods}</p>
        {/if}
      {:else}
        <p class="mt-3 text-[13px] text-faint">Play once and the frame rate of that run stays here.</p>
      {/if}
    </section>

    <section class="panel p-1">
      <button type="button" class="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left hover:bg-white/5" onclick={() => app.open("awards")}>
        <span class="min-w-0 flex-1">
          <span class="block text-[13px]">Achievements</span>
          <span class="block text-[11px] text-faint">{saves?.awards ? `${saves.awards.unlocked} of ${saves.awards.total} · ${saves.awards.score}G` : "Not read yet"}</span>
        </span>
        <ChevronRight class="size-3.5 text-faint" />
      </button>
      <button type="button" class="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left hover:bg-white/5" onclick={() => app.open("saves")}>
        <span class="min-w-0 flex-1">
          <span class="block text-[13px]">Saves</span>
          <span class="block text-[11px] text-faint">{story.slots} story {story.slots === 1 ? "slot" : "slots"}</span>
        </span>
        <ChevronRight class="size-3.5 text-faint" />
      </button>
      <button type="button" class="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left hover:bg-white/5" onclick={() => onTab("mods")}>
        <span class="min-w-0 flex-1">
          <span class="block text-[13px]">Mods</span>
          <span class="block text-[11px] text-faint">{inst.mods.length ? `${inst.mods.length} installed` : "None installed"}</span>
        </span>
        <ChevronRight class="size-3.5 text-faint" />
      </button>
      {#if vodkaOrLarp(inst) || isRevive(inst)}
        <button type="button" class="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left hover:bg-white/5" onclick={() => onTab("tzvi")}>
          <span class="min-w-0 flex-1">
            <span class="block text-[13px]">TZ-VI Settings</span>
            <span class="block text-[11px] text-faint">{vodkaOrLarp(inst) ? (inst.prefs.sim_patch ? `Simulation patch ${inst.prefs.sim_cap_ms || 150} ms` : "Simulation patch off") : "ReVive fixes"}</span>
          </span>
          <ChevronRight class="size-3.5 text-faint" />
        </button>
      {/if}
      <button type="button" class="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left hover:bg-white/5" onclick={() => onTab("settings")}>
        <span class="min-w-0 flex-1 text-[13px]">Picture and settings</span>
        <ChevronRight class="size-3.5 text-faint" />
      </button>
      <button type="button" class="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left hover:bg-white/5" onclick={() => onTab("overview")}>
        <span class="min-w-0 flex-1 text-[13px]">Your frame rates</span>
        <ChevronRight class="size-3.5 text-faint" />
      </button>
      <button type="button" class="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left text-[13px] text-muted hover:bg-white/5 hover:text-fg" onclick={() => void app.run(() => api.openSaves(inst.id))}>
        <FolderOpen class="size-3.5" />
        <span class="flex-1">Save folder</span>
      </button>
    </section>
  </aside>
</div>

{#if opened}
  {#key opened.started}
    <SessionSheet s={opened} onClose={() => (opened = null)} />
  {/key}
{/if}
