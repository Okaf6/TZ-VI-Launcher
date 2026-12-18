<script lang="ts">
  // A build's Overview: your numbers first, then sessions and shaders. PortWatch's
  // score sits under that. The side column holds PortWatch's details.
  import CountUp from "$lib/components/ui/CountUp.svelte";
  import { CircleCheck, CircleAlert, Timer, Cpu, FolderSearch, TrendingUp, TrendingDown, History } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { dateTimeOfEpoch, duration, num } from "$lib/services/format";
  import { isLarp, shaderHeapMb } from "$lib/services/builds";
  import type { Install, Session } from "$lib/types";
  import Empty from "$lib/components/ui/Empty.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import SessionRow from "$lib/components/library/SessionRow.svelte";
  import SessionSheet from "$lib/components/library/SessionSheet.svelte";
  import ShaderCard from "$lib/components/library/ShaderCard.svelte";
  import BroughtCard from "$lib/components/library/BroughtCard.svelte";
  import PortWatchStrip from "$lib/components/library/PortWatchStrip.svelte";
  import PortWatchRail from "$lib/components/library/PortWatchRail.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  let liveFps = $state<number | null>(null);
  let samples = $state<number[]>([]);
  let opened = $state<Session | null>(null);

  const running = $derived(app.running === inst.id);
  const mine = $derived(app.sessionsOf(inst.id));
  const withFps = $derived(mine.filter((s) => s.fps.avg !== null));
  const last = $derived(withFps[0] ?? null);
  const played = $derived(mine.reduce((a, s) => a + (s.ended - s.started), 0));
  const crashes = $derived(mine.filter((s) => s.ended_how === "crashed").length);
  const larp = $derived(isLarp(inst));

  /** The side column only when PortWatch has more to say than the strip shows. */
  const pwEntry = $derived(portwatch.forInstall(inst.id, inst.repo));
  const rail = $derived(!!(pwEntry?.pw || pwEntry?.effort?.summary || pwEntry?.effort?.highlights?.length || pwEntry?.effort?.blockers?.length));

  /** The average of the build's other sessions, to say whether the last one was better. */
  const before = $derived.by(() => {
    const rest = withFps.slice(1);
    return rest.length ? rest.reduce((a, s) => a + (s.fps.avg ?? 0), 0) / rest.length : null;
  });
  const delta = $derived(last?.fps.avg != null && before !== null ? last.fps.avg - before : null);
  const toneOf = (v: number | null | undefined) => (v == null ? "var(--text-faint)" : v >= 30 ? "var(--ok)" : v >= 24 ? "var(--warn)" : "var(--bad)");

  // The trend: each session's average, oldest to newest, as a line with a dot per session.
  const W = 600;
  const H = 120;
  const trend = $derived(withFps.slice(0, 24).reverse());
  const top = $derived(Math.max(45, ...trend.map((s) => s.fps.avg ?? 0)) * 1.15);
  const px = (k: number) => (trend.length > 1 ? (k / (trend.length - 1)) * W : W / 2);
  const py = (v: number) => H - (v / top) * H;
  const trendLine = $derived(trend.map((s, k) => `${k ? "L" : "M"}${px(k).toFixed(1)},${py(s.fps.avg ?? 0).toFixed(1)}`).join(" "));
  let hover = $state<number | null>(null);
  const hovered = $derived(hover !== null ? (trend[hover] ?? null) : null);

  $effect(() => {
    if (!running) {
      liveFps = null;
      samples = [];
      return;
    }
    const id = inst.id;
    const poll = async () => {
      const t = await api.logTail(id).catch(() => null);
      if (t?.fps != null) {
        liveFps = t.fps;
        samples = [...samples, t.fps].slice(-90);
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 2000);
    return () => window.clearInterval(timer);
  });

  const spark = $derived.by(() => {
    if (samples.length < 2) return "";
    const max = Math.max(60, ...samples);
    return samples.map((v, i) => `${(i / (samples.length - 1)) * 100},${40 - (v / max) * 36}`).join(" ");
  });
</script>

<div class="flex flex-col gap-6">
  <div class="grid gap-6 {rail ? 'grid-cols-[minmax(0,1fr)_340px] max-lg:grid-cols-1' : 'grid-cols-1'}">
    <div class="flex min-w-0 flex-col gap-6">
      {#if running}
        <section class="panel relative overflow-hidden p-5">
          <div class="absolute inset-0 bg-linear-to-r from-ok/8 to-transparent"></div>
          <div class="relative flex items-center gap-8">
            <div>
              <p class="eyebrow text-ok!">Live</p>
              <p class="num text-5xl leading-none">{num(liveFps, 0)}<span class="ml-1.5 text-base font-medium text-muted">fps</span></p>
            </div>
            <svg viewBox="0 0 100 40" preserveAspectRatio="none" class="h-16 flex-1" aria-hidden="true">
              {#if spark}
                <polyline points="0,40 {spark} 100,40" fill="color-mix(in oklab, var(--ok) 12%, transparent)" stroke="none" />
                <polyline points={spark} fill="none" stroke="var(--ok)" stroke-width="1.5" vector-effect="non-scaling-stroke" />
              {/if}
            </svg>
          </div>
          <p class="relative mt-3 text-xs text-muted">Read from the build's log every 2 seconds. The launcher stays still while you play, so it costs no frames.</p>
        </section>
      {/if}

      {#if mine.length === 0 && !running}
        <section class="panel p-5">
          <h3 class="font-display text-[18px] leading-tight font-bold tracking-wide uppercase">Before the first start</h3>
          <ul class="mt-3 flex flex-col gap-3 text-[13px]">
            <li class="flex gap-3">
              {#if app.status?.game_ok}<CircleCheck class="mt-px size-4 shrink-0 text-ok" />{:else}<CircleAlert class="mt-px size-4 shrink-0 text-warn" />{/if}
              <div class="flex-1">
                <p class="font-medium">{app.status?.game_ok ? "The game folder is set" : "Pick the game folder"}</p>
                <p class="text-xs text-muted">The folder with the Xbox Series game's files. The builds contain no game files.</p>
              </div>
              {#if !app.status?.game_ok}<Button size="sm" onclick={() => app.open("settings")}><FolderSearch class="size-3.5" />Pick</Button>{/if}
            </li>
            <li class="flex gap-3">
              <Timer class="mt-px size-4 shrink-0 text-info" />
              <div>
                <p class="font-medium">The first start is slow</p>
                <p class="text-xs text-muted">The build translates the game's shaders for your card first. That can take 30 to 60 minutes; let it finish once. Later starts are fast.</p>
              </div>
            </li>
            {#if larp && system.vendor === "nvidia"}
              <li class="flex gap-3">
                <Cpu class="mt-px size-4 shrink-0 text-info" />
                <div class="flex-1">
                  <p class="font-medium">NVIDIA: set the shader heap to {shaderHeapMb(system.info?.vram_gb) === 2048 ? "2 GB" : "1 GB"}</p>
                  <p class="text-xs text-muted">
                    {shaderHeapMb(system.info?.vram_gb) === 2048
                      ? "This card has room for 2 GB. Windows asks for Administrator once."
                      : "This card is 8–10 GB, so 1 GB. 2 GB fills it and the game crashes after a while. Windows asks for Administrator once."}
                  </p>
                </div>
                <Button size="sm" onclick={() => void app.run(() => api.nvProfile(inst.id, shaderHeapMb(system.info?.vram_gb)))}>Do it</Button>
              </li>
            {/if}
          </ul>
        </section>
      {/if}

      <section>
        <div class="mb-3 flex items-baseline gap-3">
          <h3 class="eyebrow flex-1">Your numbers</h3>
          {#if mine.length}
            <span class="text-xs text-faint">{mine.length} {mine.length === 1 ? "session" : "sessions"} · {duration(played)} played{#if crashes} · <span class="text-bad">{crashes} {crashes === 1 ? "crash" : "crashes"}</span>{/if}</span>
          {/if}
        </div>
        {#if last}
          <div class="panel overflow-hidden p-0">
            <div class="grid grid-cols-[auto_minmax(0,1fr)] max-xl:grid-cols-1">
              <!-- The last session -->
              <div class="flex flex-col justify-between gap-5 border-r border-line p-5 max-xl:border-r-0 max-xl:border-b">
                <div>
                  <p class="eyebrow">Last session</p>
                  <div class="mt-2 flex items-end gap-3">
                    <p class="num text-[52px] leading-[0.85]" style:color={toneOf(last.fps.avg)}><CountUp value={last.fps.avg} /></p>
                    <div class="pb-0.5">
                      <p class="eyebrow">fps avg</p>
                      {#if delta !== null && Math.abs(delta) >= 0.1}
                        <p class="mt-0.5 flex items-center gap-1 text-[11px] font-semibold {delta > 0 ? 'text-ok' : 'text-bad'}" title="Against the average of your other sessions on this build ({num(before)} fps)">
                          {#if delta > 0}<TrendingUp class="size-3" />+{:else}<TrendingDown class="size-3" />{/if}{num(delta)} vs. usual
                        </p>
                      {/if}
                    </div>
                  </div>
                  <p class="mt-2 text-[11px] text-faint">{dateTimeOfEpoch(last.started)} · {duration(last.ended - last.started)}</p>
                </div>
                <div class="grid grid-cols-3 gap-5">
                  {#each [
                    { v: last.fps.median, l: "Median", hint: undefined },
                    { v: last.fps.low5, l: "5 % low", hint: undefined },
                    { v: last.fps.low1, l: "1 % low", hint: "The slowest 1 % of moments: stutter shows here" },
                  ] as s (s.l)}
                    <div title={s.hint}>
                      <p class="num text-[22px] leading-none" style:color={toneOf(s.v)}>{num(s.v)}</p>
                      <p class="mt-1 text-[10px] font-bold tracking-[0.1em] text-faint uppercase">{s.l}</p>
                    </div>
                  {/each}
                </div>
              </div>

              <!-- The trend over sessions -->
              <div class="flex min-w-0 flex-col p-5">
                <div class="mb-3 flex items-center gap-2">
                  <p class="eyebrow flex-1">Average per session</p>
                  {#if hovered}
                    <p class="text-[11px] text-muted"><span class="num text-fg">{num(hovered.fps.avg)}</span> fps · {dateTimeOfEpoch(hovered.started)}</p>
                  {:else}
                    <p class="text-[11px] text-faint">oldest → newest · the dashed line is 30 fps</p>
                  {/if}
                </div>
                {#if trend.length > 1}
                  <!-- svelte-ignore a11y_no_static_element_interactions -->
                  <svg
                    viewBox="0 0 {W} {H}"
                    preserveAspectRatio="none"
                    class="h-32 w-full overflow-visible"
                    onpointerleave={() => (hover = null)}
                    onpointermove={(e) => {
                      const box = (e.currentTarget as SVGElement).getBoundingClientRect();
                      hover = Math.round(((e.clientX - box.left) / box.width) * (trend.length - 1));
                    }}
                  >
                    <defs>
                      <linearGradient id="trend-fill" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" stop-color="var(--accent)" stop-opacity="0.28" />
                        <stop offset="100%" stop-color="var(--accent)" stop-opacity="0" />
                      </linearGradient>
                    </defs>
                    <line x1="0" x2={W} y1={py(30)} y2={py(30)} stroke="rgb(255 255 255 / 0.25)" stroke-dasharray="4 5" vector-effect="non-scaling-stroke" />
                    <path d="{trendLine} L{W},{H} L0,{H} Z" fill="url(#trend-fill)" />
                    <path d={trendLine} fill="none" stroke="var(--accent)" stroke-width="2" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
                    {#if hover !== null && trend[hover]}
                      <line x1={px(hover)} x2={px(hover)} y1="0" y2={H} stroke="rgb(255 255 255 / 0.18)" vector-effect="non-scaling-stroke" />
                    {/if}
                  </svg>
                  <!-- The dots, drawn over the stretched chart so they stay round. -->
                  <div class="pointer-events-none relative -mt-32 h-32">
                    {#each trend as s, k (s.started)}
                      <span
                        class="absolute size-2 -translate-x-1/2 -translate-y-1/2 rounded-full ring-2 ring-[var(--card)] transition-transform {hover === k ? 'scale-150' : ''}"
                        style:left="{(px(k) / W) * 100}%"
                        style:top="{(py(s.fps.avg ?? 0) / H) * 100}%"
                        style:background={s.ended_how === "crashed" ? "var(--bad)" : toneOf(s.fps.avg)}
                      ></span>
                    {/each}
                  </div>
                {:else}
                  <div class="grid h-32 place-items-center rounded-lg border border-dashed border-line text-center">
                    <p class="max-w-64 text-xs text-faint">Play again and each session's average shows here, so you can see if a setting or an update helped.</p>
                  </div>
                {/if}
              </div>
            </div>
          </div>
        {:else}
          <Empty title="No numbers yet" body="Play it, and the launcher reads the frame rate from the build's log: average, and the lows where it stutters." />
        {/if}
      </section>

      {#if mine.length}
        <section>
          <div class="mb-3 flex items-center">
            <h3 class="eyebrow flex-1">Recent sessions</h3>
            <Button size="sm" variant="ghost" onclick={() => app.open("sessions")}><History class="size-3.5" />All sessions</Button>
          </div>
          <div class="panel divide-y divide-line overflow-hidden p-0!">
            {#each mine.slice(0, 4) as s, k (s.started)}
              <SessionRow bare {s} i={k} onOpen={() => (opened = s)} />
            {/each}
          </div>
        </section>
      {/if}

      {#if !running}<BroughtCard {inst} />{/if}
      {#if !running}<ShaderCard {inst} />{/if}
      <PortWatchStrip {inst} />
    </div>

    {#if rail}<PortWatchRail {inst} />{/if}
  </div>
</div>

{#if opened}
  {#key opened.started}
    <SessionSheet s={opened} onClose={() => (opened = null)} />
  {/key}
{/if}
