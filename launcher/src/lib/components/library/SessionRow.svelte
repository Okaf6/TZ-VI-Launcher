<script lang="ts">
  import { dateTimeOfEpoch, duration, num } from "$lib/services/format";
  import type { Session } from "$lib/types";

  interface Props {
    s: Session;
    showName?: boolean;
  }
  let { s, showName = false }: Props = $props();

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
  const ended = $derived(s.ended_how === "crashed" ? "text-bad" : s.ended_how === "stopped" ? "text-warn" : "text-ok");
  const avg = $derived(s.fps.avg ?? 0);
  const width = $derived(Math.max(4, Math.min(100, (avg / 60) * 100)));
</script>

<article class="panel flex flex-col gap-3 p-4" title={why}>
  <div class="flex items-start gap-3">
    <div class="min-w-0 flex-1">
      <p class="truncate font-display font-semibold">{showName ? s.name : dateTimeOfEpoch(s.started)}</p>
      <p class="truncate text-xs text-faint">{showName ? `${dateTimeOfEpoch(s.started)} · ` : ""}{s.version} · {s.console || "no console"} · {duration(s.ended - s.started)}</p>
    </div>
    <span class="rounded-full bg-surface-3 px-2 py-0.5 text-[11px] font-medium capitalize {ended}">{s.ended_how}</span>
  </div>
  <div>
    <div class="mb-1.5 flex items-baseline justify-between">
      <span class="font-display text-2xl font-semibold tabular">{num(s.fps.avg)}<span class="ml-1 text-xs font-medium text-muted">avg</span></span>
      <span class="text-xs text-muted tabular" title={s.fps.from === "window" ? "Read from the game's window title once a second, while it was in front and past loading" : s.fps.from === "log" ? "From the build's own frame reports while playing: loading, menus and time in other windows left out" : ""}>1% {num(s.fps.low1)} · 5% {num(s.fps.low5)} · med {num(s.fps.median)}{#if s.fps.samples === 0 && s.fps.avg === null} · no frame rate recorded{/if}</span>
    </div>
    <div class="h-1.5 overflow-hidden rounded-full bg-surface-3">
      <div class="h-full rounded-full bg-accent" style:width="{width}%"></div>
    </div>
  </div>
</article>
