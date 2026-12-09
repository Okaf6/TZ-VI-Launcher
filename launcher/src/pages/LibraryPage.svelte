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
  import CountUp from "$lib/components/ui/CountUp.svelte";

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
    <span class="glass-chip text-[10.5px] font-bold tracking-[0.1em] uppercase" title="PortWatch score, from players' reports{p.fps !== null ? '; ' + num(p.fps, 0) + ' fps on average' : ''}">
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
      class="min-w-28"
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
    <div class="mb-7 flex items-end gap-4">
      <div class="flex-1">
        <h1 class="page-title">Library</h1>
        <p class="mt-1.5 text-muted">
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
          <div class="mx-auto mb-5 grid size-14 place-items-center rounded-xl bg-accent-soft"><Plus class="size-6 text-accent-strong" /></div>
          <h2 class="section-title text-2xl">Install your first build</h2>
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
        class="spot group relative mb-6 block h-72 w-full cursor-pointer overflow-hidden rounded-xl border border-line text-left shadow-[inset_0_1px_0_rgb(255_255_255/0.06)] transition-[border-color] duration-300 animate-[rise_600ms_var(--ease-out)_both] hover:border-accent/50"
      >
        <Cover name={featured.name} art={installArt(featured.id, featured.repo)} title class="ken-burns absolute inset-0" />
        <div class="absolute inset-0 bg-linear-to-r from-black/82 via-black/25 to-transparent"></div>
        <div class="absolute inset-0 bg-linear-to-t from-black/70 via-transparent to-black/25"></div>
        <div class="absolute top-0 bottom-0 left-0 w-1 bg-accent"></div>
        <div class="absolute inset-x-0 bottom-0 h-px bg-linear-to-r from-accent via-accent/30 to-transparent"></div>
        <div class="relative flex h-full flex-col justify-end p-8">
          <p class="eyebrow mb-3 flex items-center gap-2 text-white/70!"><span class="size-1.5 rounded-full {app.running === featured.id ? 'live-dot bg-ok' : 'bg-accent-strong'}"></span>{app.running === featured.id ? "Playing now" : last ? "Jump back in" : "Ready to play"}</p>
          <h2 class="font-display text-[64px] leading-[0.9] font-bold tracking-wide text-white uppercase drop-shadow-[0_4px_24px_rgb(0_0_0/0.6)]">{featured.name}</h2>
          <p class="mt-3 flex flex-wrap items-center gap-2">
            <span class="glass-chip">{featured.version}</span>
            {#if last}
              <span class="glass-chip"><Clock class="size-3.5" />{ago(now - last.ended)}</span>
              {#if last.fps.avg !== null}<span class="glass-chip"><Gauge class="size-3.5" />{num(last.fps.avg, 0)} fps</span>{/if}
            {/if}
            {#if app.hasUpdate(featured.id)}<Badge tone="accent"><ArrowUpCircle class="size-3" />Update available</Badge>{/if}
            {#if pwOf(featured)}{@render pwChip(pwOf(featured))}{/if}
          </p>
          <div class="mt-6 flex gap-2.5">
            {@render playButton(featured, "lg")}
            <Button size="lg" class="border-white/15! bg-white/10! from-transparent! to-transparent! text-white backdrop-blur-md hover:bg-white/18!">Open</Button>
          </div>
        </div>
      </div>

      {#if featuredStats}
        {@const f = featuredStats}
        <div class="mb-8 grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.15fr)]">
          <div class="grid grid-cols-2 gap-3">
            {#each [
              { icon: Gauge, n: f.last?.fps.avg ?? null, v: "", u: "fps", l: "Last session", d: "While playing", c: fpsColor(f.last?.fps.avg ?? null) },
              { icon: Activity, n: f.last?.fps.low1 ?? null, v: "", u: "fps", l: "1% low", d: "The slowest moments", c: fpsColor(f.last?.fps.low1 ?? null) },
              { icon: Timer, n: null, v: f.played ? duration(f.played) : "—", u: "", l: "Time played", d: `${f.sessions} ${f.sessions === 1 ? "session" : "sessions"}`, c: "var(--accent)" },
              { icon: Trophy, n: f.best, v: "", u: "fps", l: "Best average", d: "One session", c: fpsColor(f.best) },
            ] as t, k (t.l)}
              {@const shown = t.n !== null || (t.v !== "" && t.v !== "—")}
              <div class="panel stripe rise overflow-hidden p-4 pl-5" style="--i: {k + 1}; --tone: {t.c}">
                <p class="eyebrow flex items-center gap-1.5"><t.icon class="size-3.5" style="color: {t.c}" />{t.l}</p>
                <p class="num mt-2 text-[34px] leading-none">
                  {#if t.n !== null}<CountUp value={t.n} />{:else}{t.v || "—"}{/if}{#if t.u && shown}<span class="ml-1.5 eyebrow">{t.u}</span>{/if}
                </p>
                <p class="mt-1.5 text-[11px] text-faint">{t.d}</p>
                {#if t.n !== null}
                  <div class="meter mt-2.5 w-24" title="Against 60 fps">
                    <div class="absolute inset-y-0 left-0" style:width="{Math.min(100, (t.n / 60) * 100)}%" style:background={t.c}></div>
                  </div>
                {/if}
              </div>
            {/each}
          </div>
          <div class="panel rise flex flex-col p-4" style="--i: 2">
            <div class="mb-2 flex items-baseline">
              <h3 class="eyebrow flex-1">Recent sessions</h3>
              <button type="button" class="text-xs text-muted hover:text-fg" onclick={() => app.open("sessions")}>All sessions</button>
            </div>
            {#if recent.length === 0}
              <p class="grid flex-1 place-items-center py-6 text-sm text-muted">Play a build and its frame rate shows here.</p>
            {:else}
              <ul class="flex flex-col">
                {#each recent as s, k (s.started)}
                  {@const v = s.fps.avg}
                  <li class="rise flex items-center gap-3 border-t border-white/5 py-2.5 first:border-t-0" style="--i: {k + 3}">
                    <span class="size-1.5 shrink-0 rounded-full" style:background={fpsColor(v)}></span>
                    <span class="w-28 shrink-0 truncate text-sm font-medium">{s.name}</span>
                    <span class="hidden w-36 shrink-0 truncate text-xs text-faint xl:block">{dateTimeOfEpoch(s.started)}</span>
                    <div class="meter min-w-0 flex-1" title="Against 60 fps; the mark is 30">
                      <div class="grow-x absolute inset-y-0 left-0" style="--i: {k + 3}" style:width="{Math.min(100, ((v ?? 0) / 60) * 100)}%" style:background={fpsColor(v)}></div>
                      <div class="absolute inset-y-0 left-1/2 w-px bg-white/30"></div>
                    </div>
                    <span class="num w-16 shrink-0 text-right text-[17px]">{v !== null ? `${num(v)}` : "—"}<span class="ml-0.5 text-[10px] font-medium text-muted">{v !== null ? "fps" : ""}</span></span>
                    <span class="w-16 shrink-0 text-right text-[10px] font-bold tracking-[0.08em] uppercase {s.ended_how === 'crashed' ? 'text-bad' : s.ended_how === 'closed' ? 'text-ok' : 'text-faint'}">{s.ended_how}</span>
                  </li>
                {/each}
              </ul>
            {/if}
          </div>
        </div>
      {/if}

      {#if rest.length}
        <h3 class="eyebrow mb-3">Also installed</h3>
        <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-4">
        {#each rest as i, k (i.id)}
          {@const l = lastOf(i)}
          <div
            role="button"
            tabindex="0"
            onclick={() => app.openBuild(i.id)}
            onkeydown={(e) => e.key === "Enter" && app.openBuild(i.id)}
            style="--i: {k + 4}"
            class="group panel lift rise cursor-pointer overflow-hidden p-0! text-left hover:border-line-strong"
          >
            <div class="relative">
              <Cover name={i.name} art={installArt(i.id, i.repo)} title class="aspect-[16/8] w-full transition-transform duration-700 ease-[var(--ease-out)] group-hover:scale-105" />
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
              <p class="truncate font-display text-[19px] leading-tight font-bold tracking-wide uppercase">{i.name}</p>
              <p class="truncate text-xs text-muted">
                {i.version}{l ? ` · played ${ago(now - l.ended)}` : " · not played yet"}{l?.fps.avg != null ? ` · ${num(l.fps.avg, 0)} fps` : ""}
              </p>
            </div>
          </div>
        {/each}
          <button
            type="button"
            onclick={() => app.open("builds")}
            class="spot rise group grid min-h-40 place-items-center rounded-[var(--radius-lg)] border border-dashed border-line-strong text-muted transition-[border-color,background-color,color] duration-300 hover:border-accent/60 hover:bg-accent/8 hover:text-fg"
            style="--i: 6"
          >
            <span class="flex flex-col items-center gap-2"><Plus class="size-5 transition-transform duration-500 ease-[var(--ease-spring)] group-hover:rotate-90" />Get another build</span>
          </button>
        </div>
      {/if}
    {/if}
  </div>
</div>
