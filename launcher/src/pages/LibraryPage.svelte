<script lang="ts">
  import { Play, Square, Plus, ArrowUpCircle, Clock, Gauge, ChevronRight, FolderSearch, Timer, Activity, Trophy } from "@lucide/svelte";
  import { app } from "$lib/stores/app.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { ago, duration, dateTimeOfEpoch, nowSeconds, num } from "$lib/services/format";
  import type { Install } from "$lib/types";
  import { installArt } from "$lib/stores/images.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { modeOf, scoreOf, fpsOf } from "$lib/services/portwatch";
  import Cover from "$lib/components/ui/Cover.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";

  const now = nowSeconds();

  /** PortWatch's score and fps for an installed build, if it is on the list. */
  function pwOf(i: Install) {
    const m = modeOf(portwatch.forInstall(i.id, i.repo)?.pw ?? null, portwatch.rt);
    const score = scoreOf(m);
    return score === null ? null : { score: Math.round(score), fps: fpsOf(m) };
  }
  const scoreColor = (v: number) => (v >= 75 ? "var(--ok)" : v >= 50 ? "var(--warn)" : "var(--bad)");

  $effect(() => {
    if (!portwatch.data && !portwatch.loading) void portwatch.load();
  });

  function lastOf(i: Install) {
    return app.sessionsOf(i.id)[0] ?? null;
  }

  /** The build to show big: the one running, else the last played, else the selected one. */
  const featured = $derived.by(() => {
    if (app.running) return app.installs.find((i) => i.id === app.running) ?? null;
    const last = app.sessions.find((s) => app.installs.some((i) => i.id === s.build));
    return app.installs.find((i) => i.id === last?.build) ?? app.selected;
  });
  const rest = $derived(app.installs.filter((i) => i.id !== featured?.id));
  /** The featured build's numbers for the strip under the big card. */
  const featuredStats = $derived.by(() => {
    if (!featured) return null;
    const list = app.sessionsOf(featured.id);
    const withFps = list.filter((s) => s.fps.avg !== null);
    return {
      played: list.reduce((a, s) => a + (s.ended - s.started), 0),
      sessions: list.length,
      last: withFps[0] ?? null,
      best: withFps.reduce<number | null>((a, s) => Math.max(a ?? 0, s.fps.avg ?? 0), null),
    };
  });
  /** The newest sessions of every build. */
  const recent = $derived(app.sessions.slice(0, 5));
  const fpsColor = (v: number | null) => (v === null ? "var(--text-faint)" : v >= 30 ? "var(--ok)" : v >= 24 ? "var(--warn)" : "var(--bad)");
  const busyJobs = $derived(Object.entries(jobs.map).filter(([id, j]) => !j.finished && !id.startsWith("mod-")));
</script>

{#snippet pwChip(p: { score: number; fps: number | null } | null)}
  {#if p}
    <span class="inline-flex items-center gap-1.5 rounded-full border border-white/12 bg-black/45 px-2 py-0.5 text-[11px] font-medium text-white/85 backdrop-blur" title="PortWatch score, from players' reports{p.fps !== null ? '; ' + num(p.fps, 0) + ' fps on average' : ''}">
      <span class="size-1.5 rounded-full" style:background={scoreColor(p.score)}></span>PortWatch {p.score}
    </span>
  {/if}
{/snippet}

{#snippet playButton(i: Install, size: "md" | "lg")}
  {#if app.running === i.id}
    <Button variant="danger" {size} class="backdrop-blur" onclick={(e) => { e.stopPropagation(); void app.stop(); }}><Square class="size-4" />Stop</Button>
  {:else}
    <Button
      variant="primary"
      {size}
      class="shadow-lg shadow-black/40"
      busy={app.starting === i.id}
      disabled={!!app.running}
      onclick={(e) => {
        e.stopPropagation();
        void app.play(i.id);
      }}
    >
      {#if app.starting !== i.id}<Play class="size-4 fill-current" />{/if}Play
    </Button>
  {/if}
{/snippet}

<div class="page-glow h-full overflow-y-auto">
  <div class="px-8 pt-8 pb-10 2xl:px-12">
    <div class="mb-6 flex items-end gap-4">
      <div class="flex-1">
        <h1 class="font-display text-[28px] leading-tight font-semibold">Library</h1>
        <p class="mt-1 text-muted">
          {app.installs.length === 0 ? "Nothing installed yet." : `${app.installs.length} ${app.installs.length === 1 ? "build" : "builds"} installed.`}
          {#if !app.status?.game_ok}<span class="text-warn"> The game folder is not picked yet.</span>{/if}
        </p>
      </div>
      {#if !app.status?.game_ok}
        <Button onclick={() => app.open("settings")}><FolderSearch class="size-4" />Pick the game folder</Button>
      {/if}
      <Button variant={app.installs.length ? "secondary" : "primary"} onclick={() => app.open("builds")}><Plus class="size-4" />Get a build</Button>
    </div>

    {#if !app.status?.game_ok}
      <div class="panel mb-6 grid gap-4 p-5 sm:grid-cols-3">
        <div>
          <p class="eyebrow">1</p>
          <p class="mt-1 font-medium">Pick the game folder</p>
          <p class="text-xs text-muted">The folder with the Xbox Series game. Every build uses it.</p>
        </div>
        <div>
          <p class="eyebrow">2</p>
          <p class="mt-1 font-medium">Get a build</p>
          <p class="text-xs text-muted">The launcher downloads it and starts it with that build's own script.</p>
        </div>
        <div>
          <p class="eyebrow">3</p>
          <p class="mt-1 font-medium">Play</p>
          <p class="text-xs text-muted">Frame rate, options and mods are on the build's page. You can change any of them.</p>
        </div>
      </div>
    {/if}

    {#if busyJobs.length}
      <button type="button" class="panel mb-6 flex w-full items-center gap-3 px-4 py-3 text-left hover:border-line-strong" onclick={() => app.open("builds")}>
        <span class="size-2 animate-pulse rounded-full bg-accent"></span>
        <span class="flex-1">{busyJobs.map(([, j]) => j.text).join(" · ")}</span>
        <ChevronRight class="size-4 text-faint" />
      </button>
    {/if}

    {#if !featured}
      <div class="panel grid place-items-center px-8 py-16 text-center">
        <div class="max-w-md">
          <div class="mx-auto mb-5 grid size-14 place-items-center rounded-2xl bg-accent-soft"><Plus class="size-6 text-accent-strong" /></div>
          <h2 class="font-display text-xl font-semibold">Install your first build</h2>
          <p class="mt-2 text-muted">
            Builds are other people's PC versions of the game. Pick one on the Builds page, ranked by players' reports. The launcher downloads it, checks it, and keeps it up to date.
          </p>
          <Button variant="primary" size="lg" class="mt-6" onclick={() => app.open("builds")}>Browse builds</Button>
        </div>
      </div>
    {:else}
      {@const last = lastOf(featured)}
      <!-- The big card: the build you play. -->
      <div
        role="button"
        tabindex="0"
        onclick={() => app.openBuild(featured.id)}
        onkeydown={(e) => e.key === "Enter" && app.openBuild(featured.id)}
        class="group relative mb-8 block h-72 w-full 2xl:h-80 cursor-pointer overflow-hidden rounded-2xl border border-line text-left shadow-2xl shadow-black/40 transition-colors hover:border-line-strong"
      >
        <Cover name={featured.name} art={installArt(featured.id, featured.repo)} title class="absolute inset-0 transition-transform duration-500 group-hover:scale-[1.02]" />
        <div class="absolute inset-0 bg-linear-to-r from-black/80 via-black/45 to-transparent"></div>
        <div class="relative flex h-full flex-col justify-end p-7">
          <p class="eyebrow mb-2 text-white/60!">{app.running === featured.id ? "Playing now" : last ? "Jump back in" : "Ready to play"}</p>
          <h2 class="font-display text-4xl font-semibold tracking-tight text-white">{featured.name}</h2>
          <p class="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-white/70">
            <span>{featured.version}</span>
            {#if last}
              <span class="flex items-center gap-1"><Clock class="size-3.5" />played {ago(now - last.ended)}</span>
              {#if last.fps.avg !== null}<span class="flex items-center gap-1"><Gauge class="size-3.5" />{num(last.fps.avg, 0)} fps average</span>{/if}
            {/if}
            {#if app.hasUpdate(featured.id)}<Badge tone="accent"><ArrowUpCircle class="size-3" />Update available</Badge>{/if}
            {#if pwOf(featured)}{@render pwChip(pwOf(featured))}{/if}
          </p>
          <div class="mt-5 flex gap-2">
            {@render playButton(featured, "lg")}
            <Button size="lg" class="border-white/15! bg-white/10! text-white backdrop-blur hover:bg-white/15!">Open</Button>
          </div>
        </div>
      </div>

      {#if featuredStats}
        {@const f = featuredStats}
        <div class="mb-8 grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)]">
          <div class="grid grid-cols-2 gap-3">
            {#each [
              { icon: Gauge, v: f.last ? num(f.last.fps.avg) : "—", u: "fps", l: "Last session, while playing", c: fpsColor(f.last?.fps.avg ?? null) },
              { icon: Activity, v: f.last ? num(f.last.fps.low1) : "—", u: "fps", l: "Its 1 % low", c: fpsColor(f.last?.fps.low1 ?? null) },
              { icon: Timer, v: f.played ? duration(f.played) : "—", u: "", l: `Played over ${f.sessions} ${f.sessions === 1 ? "session" : "sessions"}`, c: "var(--text)" },
              { icon: Trophy, v: f.best !== null ? num(f.best) : "—", u: "fps", l: "Best session average", c: fpsColor(f.best) },
            ] as t (t.l)}
              <div class="panel relative overflow-hidden p-4">
                <t.icon class="absolute top-4 right-4 size-4 text-faint" />
                <p class="font-display text-2xl leading-tight font-semibold tabular" style:color={t.c}>{t.v}{#if t.u && t.v !== "—"}<span class="ml-1 text-xs font-medium text-muted">{t.u}</span>{/if}</p>
                <p class="mt-0.5 text-xs text-muted">{t.l}</p>
              </div>
            {/each}
          </div>
          <div class="panel flex flex-col p-4">
            <div class="mb-2 flex items-baseline">
              <h3 class="eyebrow flex-1">Recent sessions</h3>
              <button type="button" class="text-xs text-muted hover:text-fg" onclick={() => app.open("sessions")}>All sessions</button>
            </div>
            {#if recent.length === 0}
              <p class="grid flex-1 place-items-center py-6 text-sm text-muted">Play a build and its frame rate shows here.</p>
            {:else}
              <ul class="flex flex-col">
                {#each recent as s (s.started)}
                  {@const v = s.fps.avg}
                  <li class="flex items-center gap-3 border-t border-line/60 py-2 first:border-t-0">
                    <span class="w-28 shrink-0 truncate text-sm font-medium">{s.name}</span>
                    <span class="w-36 shrink-0 truncate text-xs text-faint">{dateTimeOfEpoch(s.started)}</span>
                    <div class="relative h-1.5 flex-1 overflow-hidden rounded-full bg-surface-3" title="Against 60 fps; the mark is 30">
                      <div class="absolute inset-y-0 left-0 rounded-full" style:width="{Math.min(100, ((v ?? 0) / 60) * 100)}%" style:background={fpsColor(v)}></div>
                      <div class="absolute inset-y-0 left-1/2 w-px bg-white/25"></div>
                    </div>
                    <span class="w-16 shrink-0 text-right text-sm font-semibold tabular" style:color={fpsColor(v)}>{v !== null ? `${num(v)}` : "—"}<span class="ml-0.5 text-[10px] font-medium text-muted">{v !== null ? "fps" : ""}</span></span>
                    <span class="w-14 shrink-0 text-right text-xs {s.ended_how === 'crashed' ? 'text-bad' : 'text-faint'}">{s.ended_how}</span>
                  </li>
                {/each}
              </ul>
            {/if}
          </div>
        </div>
      {/if}

      {#if rest.length}
        <h3 class="eyebrow mb-3">Also installed</h3>
      {/if}
      <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-4">
        {#each rest as i (i.id)}
          {@const l = lastOf(i)}
          <div
            role="button"
            tabindex="0"
            onclick={() => app.openBuild(i.id)}
            onkeydown={(e) => e.key === "Enter" && app.openBuild(i.id)}
            class="group panel cursor-pointer overflow-hidden p-0! text-left transition-[transform,border-color] duration-200 hover:-translate-y-0.5 hover:border-line-strong"
          >
            <div class="relative">
              <Cover name={i.name} art={installArt(i.id, i.repo)} title class="aspect-[16/8] w-full" />
              <div class="absolute right-3 bottom-3 opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100">
                {@render playButton(i, "md")}
              </div>
              {#if pwOf(i)}<span class="absolute top-3 right-3">{@render pwChip(pwOf(i))}</span>{/if}
              {#if app.running === i.id}
                <span class="absolute top-3 left-3"><Badge tone="ok">Running</Badge></span>
              {:else if app.hasUpdate(i.id)}
                <span class="absolute top-3 left-3"><Badge tone="accent"><ArrowUpCircle class="size-3" />Update</Badge></span>
              {/if}
            </div>
            <div class="px-4 py-3">
              <p class="truncate font-display text-base font-semibold">{i.name}</p>
              <p class="truncate text-xs text-muted">
                {i.version}{l ? ` · played ${ago(now - l.ended)}` : " · not played yet"}{l?.fps.avg != null ? ` · ${num(l.fps.avg, 0)} fps` : ""}
              </p>
            </div>
          </div>
        {/each}
        <button
          type="button"
          onclick={() => app.open("builds")}
          class="grid {rest.length ? 'min-h-40' : 'col-span-full min-h-14'} place-items-center rounded-[var(--radius-lg)] border border-dashed border-line text-muted transition-colors hover:border-accent hover:bg-accent-soft hover:text-fg"
        >
          <span class="flex {rest.length ? 'flex-col' : ''} items-center gap-2"><Plus class="size-5" />Get another build</span>
        </button>
      </div>
    {/if}
  </div>
</div>
