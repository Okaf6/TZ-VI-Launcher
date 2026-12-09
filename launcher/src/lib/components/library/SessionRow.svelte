<script lang="ts">
  import { dateTimeOfEpoch, duration, num } from "$lib/services/format";
  import type { Session } from "$lib/types";

  interface Props {
    s: Session;
    showName?: boolean;
    /** Its place in a list, for the arrival stagger. */
    i?: number;
    /** Inside a panel that already draws the card: a row, not a card of its own. */
    bare?: boolean;
  }
  let { s, showName = false, i = 0, bare = false }: Props = $props();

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
  const tone = $derived(s.fps.avg === null ? "var(--text-faint)" : s.fps.avg >= 30 ? "var(--ok)" : s.fps.avg >= 24 ? "var(--warn)" : "var(--bad)");
  const avg = $derived(s.fps.avg ?? 0);
  const width = $derived(Math.max(4, Math.min(100, (avg / 60) * 100)));
</script>

<article class="stripe rise flex items-center gap-4 px-4 py-3.5 pl-5 {bare ? '' : 'panel'}" style="--i: {i}; --tone: {tone}" title={why}>
  <div class="w-52 min-w-0 shrink">
    <p class="truncate font-display text-[16px] leading-tight font-bold tracking-wide uppercase">{showName ? s.name : dateTimeOfEpoch(s.started)}</p>
    <p class="mt-0.5 truncate text-[11px] text-faint">{showName ? `${dateTimeOfEpoch(s.started)} · ` : ""}{s.version} · {s.console || "no console"} · {duration(s.ended - s.started)}</p>
  </div>
  <div class="min-w-0 flex-1">
    {#if s.fps.avg !== null}
      <div class="meter" title="Against 60 fps; the mark is 30">
        <div class="grow-x absolute inset-y-0 left-0" style="--i: {i}; background: {tone}" style:width="{width}%"></div>
        <div class="absolute inset-y-0 left-1/2 w-px bg-white/30"></div>
      </div>
      <p class="mt-1.5 text-[11px] text-muted tabular" title={s.fps.from === "window" ? "Read from the game's window title once a second, while it was in front and past loading" : s.fps.from === "log" ? "From the build's own frame reports while playing: loading, menus and time in other windows left out" : ""}>1% {num(s.fps.low1)} · 5% {num(s.fps.low5)} · med {num(s.fps.median)}</p>
    {:else}
      <p class="text-xs text-faint">No frame rate recorded</p>
    {/if}
  </div>
  {#if s.fps.avg !== null}
    <div class="w-20 shrink-0 text-right">
      <p class="num text-[26px] leading-none">{num(s.fps.avg)}</p>
      <p class="eyebrow">fps avg</p>
    </div>
  {/if}
  <span class="shrink-0 rounded px-1.5 py-0.5 text-[10px] font-bold tracking-[0.08em] uppercase ring-1 ring-inset {ended}">{s.ended_how}</span>
</article>
