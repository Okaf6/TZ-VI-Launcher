<!-- The selected build's Play tab: story, how it runs here, recent sessions, and the pages for it. -->
<script lang="ts">
  import { DropdownMenu } from "bits-ui";
  import { Plus, FolderOpen, ChevronRight, LifeBuoy, LayoutList, FolderInput } from "@lucide/svelte";
  import { installArt } from "$lib/stores/images.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { blockOf, modeOf, onTheRace, reported, scoreOf } from "$lib/services/portwatch";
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
  /** The same short list Builds shows for this card. One line here, so Play stays the story and the last run. */
  const cardLine = $derived.by(() => {
    const v = system.vendor === "nvidia" || system.vendor === "amd" ? system.vendor : "";
    if (!v) return null;
    const ranked = portwatch.list
      .filter((e) => {
        if (!onTheRace(e.pw) || blockOf(portwatch.data, e)) return false;
        const m = modeOf(e.pw, "best");
        return reported(m?.byVendor, v) && reported(m?.byOs, "windows");
      })
      .sort((a, b) => (scoreOf(modeOf(b.pw, "best")) ?? 0) - (scoreOf(modeOf(a.pw, "best")) ?? 0))
      .slice(0, 4);
    const top = ranked[0];
    if (!top) return null;
    const here = ranked.find((e) => app.installFor(e.key, e.repo)?.id === inst.id);
    if (here) return { here: true, name: here.name, score: scoreOf(modeOf(here.pw, "best")) };
    return { here: false, name: top.name, score: scoreOf(modeOf(top.pw, "best")) };
  });

  $effect(() => {
    if (!portwatch.data && !portwatch.loading) void portwatch.load();
  });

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

  <div class="grid gap-3 md:grid-cols-3">
    <section class="panel flex flex-col px-4 py-3.5">
      <p class="eyebrow">Story</p>
      <p class="mt-3 num text-[32px] leading-none">{storyLabel}</p>
      <p class="mt-2 truncate text-[13px] font-semibold">{story.at?.name ?? (story.title || "No story yet")}</p>
      <p class="mt-0.5 text-[12px] text-muted">{story.at ? `Chapter ${story.at.chapter} of 5` : "Read from the latest save."}</p>
      <div class="mt-auto flex gap-1 pt-3">
        {#each CHAPTERS as c (c.n)}
          {@const fill = chapterFill(c.n, story.at, story.pct)}
          <div class="h-1 flex-1 overflow-hidden rounded-sm bg-white/8" title="Chapter {c.n}">
            <div class="h-full {fill === 100 ? 'bg-ok' : 'bg-accent'} transition-[width] duration-700" style:width="{fill}%"></div>
          </div>
        {/each}
      </div>
    </section>
    <section class="panel flex flex-col px-4 py-3.5">
      <p class="eyebrow">Achievements</p>
      {#if saves?.awards}
        <p class="mt-3 num text-[32px] leading-none">{saves.awards.score}<span class="text-[16px] text-muted">G</span></p>
        <p class="mt-2 text-[13px] text-muted">{saves.awards.unlocked} of {saves.awards.total} unlocked</p>
        <div class="mt-auto pt-3">
          <div class="h-1 overflow-hidden rounded-sm bg-white/8">
            <div class="h-full bg-accent" style:width="{(saves.awards.total ? (saves.awards.unlocked / saves.awards.total) * 100 : 0)}%"></div>
          </div>
          <button type="button" class="mt-2 text-[12px] font-semibold text-muted hover:text-fg" onclick={() => app.open("awards")}>The list</button>
        </div>
      {:else}
        <p class="mt-3 num text-[32px] leading-none text-faint">—</p>
        <p class="mt-2 text-[13px] text-muted">Not read yet</p>
        <p class="mt-auto pt-3 text-[12px] text-faint">They unlock as the story goes on. The list stays in the save.</p>
      {/if}
    </section>
    <section class="panel flex flex-col px-4 py-3.5">
      <p class="eyebrow">Saves</p>
      <p class="mt-3 num text-[32px] leading-none">{story.slots}</p>
      <p class="mt-2 text-[13px] text-muted">{story.slots === 1 ? "Story slot in this build" : "Story slots in this build"}</p>
      <div class="mt-auto flex gap-4 pt-3 text-[12px] font-semibold text-muted">
        <button type="button" class="hover:text-fg" onclick={() => app.open("saves")}>Jump to a chapter</button>
        <button type="button" class="hover:text-fg" onclick={() => void app.run(() => api.openSaves(inst.id))}><FolderOpen class="mr-1 inline size-3.5" />Folder</button>
      </div>
    </section>
  </div>

  <section>
    <div class="mb-2 flex items-baseline gap-3">
      <p class="eyebrow flex-1">Your builds</p>
      {#if cardLine}
        <p class="text-[12px] text-muted">
          {#if cardLine.here}In the top four on this card{:else}{cardLine.name} ranks highest on this card{/if}
        </p>
      {/if}
    </div>
    <div class="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-3">
      {#each app.installs as i (i.id)}
        {@const on = i.id === inst.id}
        <button
          type="button"
          onclick={() => { if (!on) void app.select(i.id); }}
          class="panel overflow-hidden p-0 text-left {on ? 'ring-1 ring-accent ring-inset' : 'hover:border-line-strong'}"
        >
          <span class="relative block h-20 overflow-hidden">
            <Cover name={i.name} art={installArt(i.id, i.repo)} tile={false} class="absolute inset-0" />
            <span class="absolute inset-0 bg-linear-to-t from-black/80 via-black/15 to-transparent"></span>
            <span class="absolute right-2 bottom-2 rounded-full bg-black/55 px-2 py-0.5 text-[11px] font-semibold text-white/90">{i.version}</span>
          </span>
          <span class="block px-3 py-2.5">
            <span class="block truncate text-[14px] font-semibold">{i.name}</span>
            <span class="mt-0.5 block truncate text-[12px] {app.running === i.id ? 'text-ok' : 'text-faint'}">{app.running === i.id ? "Playing now" : on ? "Ready" : "Switch"}</span>
          </span>
          {#if on}<span class="block h-[3px] bg-linear-to-r from-accent to-accent-2"></span>{/if}
        </button>
      {/each}
      <DropdownMenu.Root>
        <DropdownMenu.Trigger class="panel flex min-h-[132px] w-full flex-col items-start justify-center gap-1 border-dashed px-4 py-3 text-left text-muted hover:border-line-strong hover:text-fg">
          <span class="grid size-9 place-items-center rounded-full border border-dashed border-line"><Plus class="size-4" /></span>
          <span class="mt-1 block text-[14px] font-semibold text-fg">Add a build</span>
          <span class="block text-[12px] text-faint">PortWatch, or a folder you already have</span>
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content align="start" sideOffset={6} class="z-50 w-64 rounded-lg glass-pop p-1 animate-pop-in">
            <DropdownMenu.Item class="flex h-8 cursor-default items-center gap-2.5 rounded-md px-2.5 text-[13px] outline-none data-highlighted:bg-accent/18" onSelect={() => app.open("builds")}><LayoutList class="size-4 text-muted" />From the PortWatch list</DropdownMenu.Item>
            <DropdownMenu.Item class="flex h-8 cursor-default items-center gap-2.5 rounded-md px-2.5 text-[13px] outline-none data-highlighted:bg-accent/18" onSelect={() => void app.importFolder()}><FolderInput class="size-4 text-muted" />From a folder on this PC</DropdownMenu.Item>
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
    </div>
  </section>

  <section class="panel p-0">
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
      <p class="border-t border-line px-4 py-4 text-[12.5px] text-faint">No sessions yet. The frame rate of each run stays on Overview.</p>
    {/each}
  </section>
</div>

{#if opened}
  {#key opened.started}
    <SessionSheet s={opened} onClose={() => (opened = null)} />
  {/key}
{/if}
