<script lang="ts">
  import { ChevronRight, Trash2 } from "@lucide/svelte";
  import { app } from "$lib/stores/app.svelte";
  import { dateTimeOfEpoch, duration, num } from "$lib/services/format";
  import { changeDelta, setupLine } from "$lib/services/sessions";
  import type { Session } from "$lib/types";

  interface Props {
    s: Session;
    showName?: boolean;
    /** Its place in a list, for the arrival stagger. */
    i?: number;
    /** Inside a panel that already draws the card: a row, not a card of its own. */
    bare?: boolean;
    /** The row's own day is shown above it: give the time of day only. */
    timeOnly?: boolean;
    /** Opens the session's details. */
    onOpen?: () => void;
    /** Shows a delete button on hover. */
    onDelete?: () => void;
  }
  let { s, showName = false, i = 0, bare = false, timeOnly = false, onOpen, onDelete }: Props = $props();

  function plain(line: string): string {
    return line.replace(/\u001b\[[0-9;]*[A-Za-z]/g, "");
  }
  /** The "SDL3.dll not loaded" line is a warning. That file is optional and is not in the package. */
  function notable(line: string): string {
    const text = plain(line).trim();
    if (/SDL3\.dll not loaded/i.test(text)) return "";
    const level = text.split("Z")[1]?.trim().split(/\s+/)[0]?.toLowerCase();
    if (level === "warn" || level === "info" || level === "debug") return "";
    return text;
  }
  const exitName = $derived.by(() => {
    if (s.exit_code === null || s.exit_code === 0) return "";
    const code = s.exit_code >>> 0;
    const names: Record<number, string> = {
      0xc0000374: "The game crashed: the Windows heap reported corruption.",
      0x887a0005: "The graphics device was removed. On an NVIDIA card the build's shader-heap script is the usual fix.",
      0xc0000135: "A Windows runtime DLL is missing.",
    };
    return names[code] ?? `Exit code 0x${code.toString(16).toUpperCase()}`;
  });
  const why = $derived([exitName, ...s.errors.map(notable)].filter(Boolean).join("\n") || undefined);
  const ended = $derived(s.ended_how === "crashed" ? "bg-bad/12 text-bad ring-bad/25" : s.ended_how === "closed" ? "bg-ok/10 text-ok ring-ok/20" : "bg-white/5 text-muted ring-white/10");
  const toneOf = (v: number | null) => (v === null ? "var(--text-faint)" : v >= 30 ? "var(--ok)" : v >= 24 ? "var(--warn)" : "var(--bad)");
  const tone = $derived(toneOf(s.fps.avg));

  const when = $derived(new Date(s.started * 1000));
  const clock = $derived(when.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" }));
  const title = $derived(showName ? s.name : timeOnly ? clock : dateTimeOfEpoch(s.started));
  const meta = $derived(
    [showName ? (timeOnly ? clock : dateTimeOfEpoch(s.started)) : "", duration(s.ended - s.started), s.version, s.console || "no console"].filter(Boolean).join(" · "),
  );
  const setup = $derived(setupLine(s));
  const changed = $derived(changeDelta(app.sessionsOf(s.build), s));

  // The sparkline: fps over the session, against 30.
  const W = 240;
  const H = 40;
  const points = $derived(s.fps.timeline ?? []);
  const top = $derived(Math.max(45, ...points.map((p) => p[1])) * 1.1);
  const t0 = $derived(points[0]?.[0] ?? 0);
  const span = $derived(Math.max(1, (points[points.length - 1]?.[0] ?? 1) - t0));
  const line = $derived(points.map((p, k) => `${k ? "L" : "M"}${(((p[0] - t0) / span) * W).toFixed(1)},${(H - (p[1] / top) * H).toFixed(1)}`).join(" "));
  const y30 = $derived(H - (30 / top) * H);
  const grad = $derived(`spark-${s.build}-${s.started}`.replace(/[^a-zA-Z0-9_-]/g, "-"));
  const avgWidth = $derived(Math.max(4, Math.min(100, ((s.fps.avg ?? 0) / 60) * 100)));
</script>

<article
  class="rise group relative flex items-center gap-5 px-5 py-3.5 transition-colors duration-200 {bare ? '' : 'panel'} {onOpen ? 'hover:bg-white/[0.035]' : ''}"
  style="--i: {i}"
  title={onOpen ? undefined : why}
>
  {#if onOpen}
    <!-- The whole row opens the session; the delete button sits above this. -->
    <button type="button" class="absolute inset-0 z-0 cursor-pointer rounded-[inherit] focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent" aria-label="Open the session of {dateTimeOfEpoch(s.started)}" onclick={onOpen}></button>
  {/if}

  <span class="pointer-events-none relative h-9 w-1 shrink-0 rounded-full opacity-80" style:background={tone}></span>

  <div class="pointer-events-none relative w-60 min-w-0 shrink">
    <p class="truncate font-display text-[16px] leading-tight font-bold tracking-wide uppercase">{title}</p>
    <p class="mt-0.5 truncate text-[11px] text-faint">{meta}</p>
    {#if setup || s.note || changed}
      <p class="mt-0.5 truncate text-[11px] text-muted">
        {#if setup}{setup}{/if}
        {#if s.note}<span class={setup ? "text-faint" : ""}>{setup ? " · " : ""}{s.note}</span>{/if}
        {#if changed}
          <span class={changed.avg >= 0 ? "text-ok" : "text-bad"}>
            {setup || s.note ? " · " : ""}{changed.what} {changed.avg >= 0 ? "+" : ""}{num(changed.avg)}
          </span>
        {/if}
      </p>
    {/if}
  </div>

  <div class="pointer-events-none relative min-w-0 flex-1">
    {#if s.fps.avg === null}
      <p class="text-xs text-faint">No frame rate recorded</p>
    {:else if points.length >= 2}
      <svg viewBox="0 0 {W} {H}" preserveAspectRatio="none" class="block h-10 w-full overflow-visible" aria-hidden="true">
        <defs>
          <linearGradient id={grad} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stop-color={tone} stop-opacity="0.32" />
            <stop offset="100%" stop-color={tone} stop-opacity="0" />
          </linearGradient>
        </defs>
        <line x1="0" x2={W} y1={y30} y2={y30} stroke="rgb(255 255 255 / 0.22)" stroke-dasharray="3 4" vector-effect="non-scaling-stroke" />
        <path d="{line} L{W},{H} L0,{H} Z" fill="url(#{grad})" />
        <path d={line} fill="none" stroke={tone} stroke-width="1.5" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
      </svg>
    {:else}
      <div class="meter" title="Against 60 fps; the mark is 30">
        <div class="grow-x absolute inset-y-0 left-0" style="--i: {i}; background: {tone}" style:width="{avgWidth}%"></div>
        <div class="absolute inset-y-0 left-1/2 w-px bg-white/30"></div>
      </div>
    {/if}
  </div>

  {#if s.fps.avg !== null}
    <div class="pointer-events-none relative hidden shrink-0 gap-4 text-right xl:flex" title={s.fps.from === "window" ? "Read from the game's window title once a second, while it was in front and past loading" : s.fps.from === "log" ? "From the build's own frame reports while playing: loading, menus and time in other windows left out" : undefined}>
      {#each [{ l: "1% low", v: s.fps.low1 }, { l: "5% low", v: s.fps.low5 }, { l: "median", v: s.fps.median }] as m (m.l)}
        <div class="w-12">
          <p class="num text-[15px] leading-none" style:color={toneOf(m.v)}>{num(m.v)}</p>
          <p class="mt-1 text-[9.5px] font-bold tracking-[0.1em] text-faint uppercase">{m.l}</p>
        </div>
      {/each}
    </div>
    <div class="pointer-events-none relative w-20 shrink-0 text-right">
      <p class="num text-[26px] leading-none" style:color={tone}>{num(s.fps.avg)}</p>
      <p class="eyebrow mt-0.5">fps avg</p>
    </div>
  {/if}

  <span class="pointer-events-none relative w-[4.5rem] shrink-0 text-right" title={why}>
    <span class="rounded px-1.5 py-0.5 text-[10px] font-bold tracking-[0.08em] uppercase ring-1 ring-inset {ended}">{s.ended_how}</span>
  </span>

  {#if onDelete}
    <button
      type="button"
      class="press relative z-10 grid size-7 shrink-0 place-items-center rounded-md text-faint opacity-0 transition-all duration-150 group-hover:opacity-100 hover:bg-bad/15 hover:text-bad focus-visible:opacity-100"
      aria-label="Delete this session"
      title="Delete this session"
      onclick={onDelete}
    >
      <Trash2 class="size-3.5" />
    </button>
  {/if}
  {#if onOpen}<ChevronRight class="pointer-events-none relative size-4 shrink-0 text-faint transition-transform duration-200 group-hover:translate-x-0.5 group-hover:text-fg" />{/if}
</article>
