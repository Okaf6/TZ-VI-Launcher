<script lang="ts">
  import { FolderOpen, Terminal, TriangleAlert, CircleCheck, Square, Clock, Monitor, Cpu, LifeBuoy, Gauge, Puzzle, Eraser } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { dateTimeOfEpoch, duration, num } from "$lib/services/format";
  import { changeDelta, modCost, setupLine } from "$lib/services/sessions";
  import { explain, hexCode, type CrashAction } from "$lib/services/crash";
  import { isLarp, shaderHeapMb } from "$lib/services/builds";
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
  const setup = $derived(s ? setupLine(s) : "");
  const changed = $derived(s ? changeDelta(app.sessionsOf(s.build), s) : null);
  const cost = $derived(s ? modCost(app.sessionsOf(s.build), s.setup?.mods ?? "") : null);
  const crashText = $derived(s ? [s.exit_code !== null ? `exit code ${hexCode(s.exit_code)}` : "", ...s.errors].filter(Boolean).join("\n") : "");
  const crashHit = $derived(s?.ended_how === "crashed" ? (explain(crashText)[0] ?? null) : null);
  const modsOn = $derived(!!s?.setup?.mods && s.setup.mods !== "no mods");
  const inst = $derived(s ? (app.installs.find((i) => i.id === s.build) ?? null) : null);
  const larp = $derived(inst ? isLarp(inst) : false);
  const nvidia = $derived((system.info?.gpu ?? "").toLowerCase().includes("nvidia"));
  const crashButtons = $derived.by(() => {
    if (!crashHit && !modsOn) return [] as { a: CrashAction; label: string }[];
    const labels: Record<CrashAction, string> = {
      "nv-heap": "Bigger NVIDIA shader cache",
      "no-mods": "Play without mods",
      "clear-shaders": "Clear shaders",
      settings: "Settings",
      "game-folder": "Game folder",
      console: "Console",
    };
    const out: { a: CrashAction; label: string }[] = [];
    const push = (a: CrashAction) => {
      if (a === "nv-heap" && !(larp && nvidia)) return;
      if (a === "clear-shaders" && !larp) return;
      if (a === "no-mods" && !inst) return;
      if (!out.some((x) => x.a === a)) out.push({ a, label: labels[a] });
    };
    if (modsOn) push("no-mods");
    for (const a of crashHit?.actions ?? []) push(a);
    return out;
  });
  let note = $state("");
  let noting = $state(false);
  $effect(() => {
    note = s?.note ?? "";
  });

  async function saveNote() {
    if (!s) return;
    noting = true;
    const ok = await app.run(() => api.setSessionNote(s.build, s.started, note));
    noting = false;
    if (ok) toasts.show(note.trim() ? "Note saved." : "Note cleared.", "ok");
  }

  async function crashAct(a: CrashAction) {
    if (!s) return;
    const inst = app.installs.find((i) => i.id === s.build);
    if (a === "nv-heap" && inst) {
      const mb = shaderHeapMb(system.info?.vram_gb);
      const ok = await app.run(() => api.nvProfile(inst.id, mb));
      if (ok !== null) toasts.show(`Windows asks for Administrator, then sets the shader heap to ${mb === 2048 ? "2 GB" : "1 GB"}.`, "ok");
    } else if (a === "no-mods" && inst) {
      onClose();
      await app.play(inst.id, true);
    } else if (a === "clear-shaders" && inst) {
      const cleared = await app.run(() => api.shaderClear(inst.id));
      if (cleared) toasts.show("Shader cache cleared. The next start builds it again.", "ok");
    } else if (a === "settings") {
      onClose();
      app.openBuild(s.build);
    } else if (a === "game-folder") {
      onClose();
      app.open("settings");
    } else {
      onClose();
      app.open("console");
    }
  }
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
      {#if setup}<p class="mt-1.5 text-[12.5px] text-fg/80">{setup}</p>{/if}
    {/snippet}

    <div class="flex flex-col gap-4 px-5 pb-5">
      <form
        class="flex items-center gap-2"
        onsubmit={(e) => {
          e.preventDefault();
          void saveNote();
        }}
      >
        <input
          class="h-8 min-w-0 flex-1 rounded-md bg-surface-3 px-2.5 text-[13px] outline-none ring-1 ring-inset ring-line placeholder:text-faint focus:ring-accent"
          maxlength="80"
          placeholder="A note for this run"
          aria-label="Note for this session"
          bind:value={note}
        />
        <Button size="sm" type="submit" busy={noting} disabled={note.trim() === (s.note ?? "").trim()}>Save note</Button>
      </form>

      {#if changed}
        <p class="text-[12.5px] text-muted">
          <span class="font-semibold text-fg">{changed.what}</span>
          <span class={changed.avg >= 0 ? "text-ok" : "text-bad"}> {changed.avg >= 0 ? "+" : ""}{num(changed.avg)} avg</span>
          {#if changed.low1 !== null}<span class={changed.low1 >= 0 ? "text-ok" : "text-bad"}>, {changed.low1 >= 0 ? "+" : ""}{num(changed.low1)} on the 1% low</span>{/if}
          <span> vs the {changed.runs === 1 ? "run" : `${changed.runs} runs`} before.</span>
        </p>
      {/if}
      {#if cost}
        <p class="text-[12.5px] text-muted">
          Last {cost.withN} with {s.setup?.mods}: <span class="num text-fg">{num(cost.withAvg)}</span> avg.
          Last {cost.bareN} with mods off: <span class="num text-fg">{num(cost.bareAvg)}</span> avg.
        </p>
      {/if}

      {#if s.ended_how === "crashed"}
        <section class="rounded-lg border border-bad/30 bg-bad/8 px-4 py-3">
          <p class="text-[10.5px] font-bold tracking-[0.12em] text-bad uppercase">{crashHit?.title ?? "The game stopped"}{modsOn ? ` · ${s.setup.mods} on` : ""}</p>
          <p class="mt-1 text-[12.5px] text-muted">{crashHit?.means ?? exitText(s.exit_code)}</p>
          <div class="mt-3 flex flex-wrap gap-2">
            {#each crashButtons as b, k (b.a)}
              <Button size="sm" variant={k === 0 ? "primary" : "ghost"} onclick={() => void crashAct(b.a)}>
                {#if b.a === "nv-heap"}<Gauge class="size-3.5" />{:else if b.a === "no-mods"}<Puzzle class="size-3.5" />{:else if b.a === "clear-shaders"}<Eraser class="size-3.5" />{/if}
                {b.label}
              </Button>
            {/each}
            <Button size="sm" variant="ghost" onclick={() => { onClose(); app.open("crash"); }}><LifeBuoy class="size-3.5" />Crash helper</Button>
          </div>
        </section>
      {/if}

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
