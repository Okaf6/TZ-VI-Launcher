<script lang="ts">
  import { FolderOpen, Terminal, TriangleAlert, CircleCheck, Square, Clock, Monitor, Cpu } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { dateTimeOfEpoch, duration, num } from "$lib/services/format";
  import type { Session } from "$lib/types";
  import Sheet from "$lib/components/ui/Sheet.svelte";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    /** The session shown, or null for closed. */
    s: Session | null;
    onClose: () => void;
  }
  let { s, onClose }: Props = $props();
  let open = $state(true);

  const tone = (v: number | null | undefined) => (v == null ? "var(--text-faint)" : v >= 30 ? "var(--ok)" : v >= 24 ? "var(--warn)" : "var(--bad)");

  function plain(line: string): string {
    return line.replace(/\u001b\[[0-9;]*[A-Za-z]/g, "").trim();
  }
  function exitText(code: number | null): string {
    if (code === null) return "No exit code";
    if (code === 0) return "Closed normally (exit 0)";
    const c = code >>> 0;
    const names: Record<number, string> = {
      0xc0000374: "Windows reported heap corruption",
      0xc0000005: "Access violation: the game read or wrote memory it should not",
      0x887a0005: "The graphics device was removed (driver reset or out of video memory)",
      0x887a0006: "The graphics device hung",
      0xc0000135: "A Windows runtime DLL is missing",
      0xc0000409: "A stack buffer overrun was caught",
      0x80000003: "A breakpoint was hit",
    };
    return `${names[c] ?? "Unknown exit"} · 0x${c.toString(16).toUpperCase()}`;
  }

  // The build's other sessions, to compare with.
  const others = $derived(s ? app.sessions.filter((x) => x.build === s.build && x.started !== s.started && x.fps.avg !== null) : []);
  const buildAvg = $derived(others.length ? others.reduce((a, x) => a + (x.fps.avg ?? 0), 0) / others.length : null);
  const delta = $derived(s?.fps.avg != null && buildAvg !== null ? s.fps.avg - buildAvg : null);

  // The chart: fps over the session, against 30 and 60.
  const W = 640;
  const H = 180;
  const points = $derived(s?.fps.timeline ?? []);
  const top = $derived(Math.max(60, ...points.map((p) => p[1])) * 1.08);
  const t0 = $derived(points[0]?.[0] ?? 0);
  const span = $derived(Math.max(1, (points[points.length - 1]?.[0] ?? 1) - t0));
  const x = (t: number) => ((t - t0) / span) * W;
  const y = (f: number) => H - (f / top) * H;
  const line = $derived(points.map((p, k) => `${k ? "L" : "M"}${x(p[0]).toFixed(1)},${y(p[1]).toFixed(1)}`).join(" "));
  const area = $derived(points.length ? `${line} L${W},${H} L0,${H} Z` : "");
  let hover = $state<number | null>(null);
  const hp = $derived(hover !== null ? (points[hover] ?? null) : null);
  function move(e: PointerEvent) {
    const box = (e.currentTarget as SVGElement).getBoundingClientRect();
    const at = t0 + ((e.clientX - box.left) / box.width) * span;
    let best = 0;
    for (let k = 1; k < points.length; k++) if (Math.abs((points[k]?.[0] ?? 0) - at) < Math.abs((points[best]?.[0] ?? 0) - at)) best = k;
    hover = points.length ? best : null;
  }

  // How the time split between bands of frame rate.
  const bands = $derived.by(() => {
    if (points.length < 2) return [];
    const defs = [
      { l: "Under 20", c: "var(--bad)", test: (f: number) => f < 20 },
      { l: "20–30", c: "var(--warn)", test: (f: number) => f >= 20 && f < 30 },
      { l: "30–45", c: "color-mix(in oklab, var(--ok) 70%, var(--warn))", test: (f: number) => f >= 30 && f < 45 },
      { l: "45+", c: "var(--ok)", test: (f: number) => f >= 45 },
    ];
    return defs.map((d) => ({ ...d, share: points.filter((p) => d.test(p[1])).length / points.length }));
  });

  const figures = $derived(
    s
      ? [
          { l: "Average", v: s.fps.avg, u: "fps", c: tone(s.fps.avg) },
          { l: "Median", v: s.fps.median, u: "fps", c: tone(s.fps.median) },
          { l: "1 % low", v: s.fps.low1, u: "fps", c: tone(s.fps.low1) },
          { l: "5 % low", v: s.fps.low5, u: "fps", c: tone(s.fps.low5) },
          { l: "Best", v: s.fps.max, u: "fps", c: "var(--text)" },
          { l: "Worst", v: s.fps.min ?? null, u: "fps", c: "var(--text)" },
        ]
      : [],
  );
  const errors = $derived((s?.errors ?? []).map(plain).filter(Boolean));
</script>

{#if s}
  <Sheet bind:open title={s.name} width="w-[820px]" onClose={() => onClose()}>
    {#snippet header()}
      <p class="eyebrow">Session</p>
      <p class="mt-0.5 font-display text-[30px] leading-none font-bold tracking-wide uppercase">{s.name}</p>
      <p class="mt-1.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[12px] text-muted">
        <span class="flex items-center gap-1"><Clock class="size-3.5" />{dateTimeOfEpoch(s.started)} · {duration(s.ended - s.started)}</span>
        <span>{s.version}</span>
        <span class="flex items-center gap-1"><Monitor class="size-3.5" />{s.console || "no console"}</span>
        <span class="flex items-center gap-1"><Cpu class="size-3.5" />{s.launch === "script" ? "build's own script" : "its program"}</span>
      </p>
    {/snippet}

    <div class="flex flex-col gap-4 px-5 pb-5">
      <!-- How it ended. -->
      <div
        class="stripe relative flex items-center gap-3 rounded-lg border border-line bg-card px-4 py-3"
        style="--tone: {s.ended_how === 'crashed' ? 'var(--bad)' : s.ended_how === 'closed' ? 'var(--ok)' : 'var(--text-faint)'}"
      >
        {#if s.ended_how === "crashed"}<TriangleAlert class="size-4 text-bad" />{:else if s.ended_how === "closed"}<CircleCheck class="size-4 text-ok" />{:else}<Square class="size-4 text-muted" />{/if}
        <div class="min-w-0 flex-1">
          <p class="text-[10.5px] font-bold tracking-[0.12em] uppercase {s.ended_how === 'crashed' ? 'text-bad' : s.ended_how === 'closed' ? 'text-ok' : 'text-muted'}">{s.ended_how === "stopped" ? "Stopped from the launcher" : s.ended_how}</p>
          <p class="truncate text-[12.5px] text-muted">{exitText(s.exit_code)}</p>
        </div>
        {#if delta !== null}
          <div class="text-right">
            <p class="num text-[20px] leading-none" style:color={delta >= 0 ? "var(--ok)" : "var(--bad)"}>{delta >= 0 ? "+" : ""}{num(delta)}</p>
            <p class="eyebrow">fps vs its other {others.length}</p>
          </div>
        {/if}
      </div>

      {#if s.fps.avg === null}
        <p class="rounded-lg border border-line bg-card px-4 py-6 text-center text-muted">No frame rate was recorded for this session.</p>
      {:else}
        <div class="grid grid-cols-6 gap-2">
          {#each figures as f (f.l)}
            <div class="stat-tile px-3! py-2.5!">
              <p class="eyebrow">{f.l}</p>
              <p class="num mt-1 text-[26px] leading-none" style:color={f.c}>{num(f.v)}</p>
            </div>
          {/each}
        </div>

        <!-- The chart. -->
        <section class="rounded-lg border border-line bg-[#09090b] p-4">
          <div class="mb-2 flex items-baseline gap-3">
            <p class="eyebrow flex-1">Frame rate over the session</p>
            {#if hp}
              {@const p = hp}
              <p class="text-[11px] text-muted tabular">{duration(Math.max(0, p[0] - s.started))} in · <span class="num text-[15px]" style:color={tone(p[1])}>{num(p[1])}</span> fps</p>
            {/if}
          </div>
          {#if points.length < 2}
            <p class="py-8 text-center text-[12.5px] text-faint">This session was recorded before the launcher kept the frame rate over time. New sessions have it.</p>
          {:else}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" class="h-44 w-full overflow-visible" onpointermove={move} onpointerleave={() => (hover = null)}>
              <defs>
                <linearGradient id="fps-fill" x1="0" x2="0" y1="0" y2="1">
                  <stop offset="0" stop-color="var(--accent)" stop-opacity="0.35" />
                  <stop offset="1" stop-color="var(--accent)" stop-opacity="0" />
                </linearGradient>
              </defs>
              {#each [30, 60] as mark (mark)}
                <line x1="0" x2={W} y1={y(mark)} y2={y(mark)} stroke={mark === 30 ? "var(--warn)" : "rgb(255 255 255 / 0.12)"} stroke-dasharray="4 5" stroke-width="1" vector-effect="non-scaling-stroke" />
              {/each}
              <path d={area} fill="url(#fps-fill)" />
              <path d={line} fill="none" stroke="var(--accent-strong)" stroke-width="1.75" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
              {#if hp}
                {@const p = hp}
                <line x1={x(p[0])} x2={x(p[0])} y1="0" y2={H} stroke="rgb(255 255 255 / 0.25)" vector-effect="non-scaling-stroke" />
                <circle cx={x(p[0])} cy={y(p[1])} r="3.5" fill={tone(p[1])} vector-effect="non-scaling-stroke" />
              {/if}
            </svg>
            <div class="mt-1 flex justify-between text-[10px] text-faint tabular">
              <span>start</span><span class="text-warn">— 30 fps</span><span>{duration(span)}</span>
            </div>
          {/if}
        </section>

        {#if bands.length}
          <section>
            <p class="eyebrow mb-2">Time spent at</p>
            <div class="flex h-2.5 overflow-hidden rounded-sm bg-white/5">
              {#each bands as b (b.l)}<div style:width="{b.share * 100}%" style:background={b.c} title="{b.l} fps: {Math.round(b.share * 100)} %"></div>{/each}
            </div>
            <div class="mt-2 flex flex-wrap gap-x-5 gap-y-1">
              {#each bands as b (b.l)}
                <span class="flex items-center gap-1.5 text-[11.5px] text-muted"><span class="size-2 rounded-sm" style:background={b.c}></span>{b.l} fps <b class="num text-[14px] text-fg">{Math.round(b.share * 100)}%</b></span>
              {/each}
            </div>
          </section>
        {/if}

        <div class="grid grid-cols-4 gap-2 text-[12px]">
          {#each [
            { l: "Under 30 fps", v: s.fps.under30 != null ? `${Math.round(s.fps.under30 * 100)} %` : "—" },
            { l: "99th pct frame", v: s.fps.p99_ms != null ? `${num(s.fps.p99_ms)} ms` : "—" },
            { l: "Draws a frame", v: s.fps.draws != null ? Math.round(s.fps.draws).toLocaleString() : "—" },
            { l: "Readings", v: `${s.fps.samples} · ${s.fps.from === "window" ? "window title" : "build log"}` },
          ] as m (m.l)}
            <div class="rounded-md border border-line bg-card px-3 py-2">
              <p class="eyebrow">{m.l}</p>
              <p class="mt-0.5 font-semibold text-fg">{m.v}</p>
            </div>
          {/each}
        </div>
      {/if}

      {#if errors.length}
        <section>
          <p class="eyebrow mb-2">Log lines with errors ({errors.length})</p>
          <pre class="max-h-48 overflow-auto rounded-lg border border-bad/25 bg-bad/5 p-3 font-mono text-[11.5px] leading-relaxed text-[#ffb3b5] selectable">{errors.join("\n")}</pre>
        </section>
      {/if}

      <div class="flex gap-2 border-t border-line pt-4">
        <Button size="sm" onclick={() => void app.run(() => api.openBuild(s.build, "logs"))}><FolderOpen class="size-3.5" />Open logs</Button>
        <Button size="sm" variant="ghost" onclick={() => { onClose(); app.open("console"); }}><Terminal class="size-3.5" />Console</Button>
        <span class="flex-1"></span>
        {#if app.installs.some((i) => i.id === s.build)}
          <Button size="sm" variant="ghost" onclick={() => { onClose(); app.openBuild(s.build); }}>Open {s.name}</Button>
        {/if}
      </div>
    </div>
  </Sheet>
{/if}
