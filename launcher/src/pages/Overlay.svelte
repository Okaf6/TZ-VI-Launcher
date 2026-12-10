<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "$lib/api/commands";
  import type { OverlayView } from "$lib/types";

  let view = $state<OverlayView | null>(null);
  let hist = $state<number[]>([]);

  onMount(() => {
    let stop = false;
    const tick = () => {
      if (stop) return;
      void api.overlaySample().then((next) => {
        if (stop) return;
        view = next;
        if (next?.fps != null && Number.isFinite(next.fps)) hist = [...hist.slice(-119), next.fps];
      }).catch(() => {
        if (!stop) view = null;
      }).finally(() => {
        if (!stop) window.setTimeout(tick, 500);
      });
    };
    tick();
    return () => {
      stop = true;
    };
  });

  const right = $derived(view?.corner === "tr" || view?.corner === "br");
  const bottom = $derived(view?.corner === "bl" || view?.corner === "br");
  const scale = $derived(Math.max(60, ...hist, 1));
  const points = $derived(hist.map((v, i) => {
    const x = hist.length < 2 ? 0 : (i / (hist.length - 1)) * 100;
    const y = 28 - (Math.min(v, scale) / scale) * 26;
    return `${x.toFixed(2)},${y.toFixed(2)}`;
  }).join(" "));

  function num(v: number | null | undefined, digits = 1): string {
    if (v == null || !Number.isFinite(v)) return "—";
    return v.toFixed(digits);
  }

  function gb(bytes: number | null | undefined): string {
    if (bytes == null || !Number.isFinite(bytes)) return "—";
    return (bytes / 1024 / 1024 / 1024).toFixed(1);
  }

  function pair(used: number | null | undefined, total: number | null | undefined): string {
    if (used == null) return "—";
    return total != null && total > 0 ? `${gb(used)} / ${gb(total)} GB` : `${gb(used)} GB`;
  }

  function share(used: number | null | undefined, total: number | null | undefined): number {
    if (used == null || total == null || total <= 0) return 0;
    return Math.max(0, Math.min(100, (used / total) * 100));
  }
</script>

{#if view}
  <div class="hud" class:right class:bottom>
    <div class="chip" data-color={view.color} data-style={view.style}>
      {#if view.show_fps}
        <p class="fps" class:low={view.color === "white" && view.fps != null && view.fps < 30} class:mid={view.color === "white" && view.fps != null && view.fps >= 30 && view.fps < 45}>{num(view.fps)}<span>fps</span></p>
      {/if}
      {#if view.style === "graph" && hist.length > 1}
        <svg class="graph" viewBox="0 0 100 28" preserveAspectRatio="none" aria-hidden="true">
          <polyline fill="none" stroke-width="1.6" points={points} />
        </svg>
        <p class="scale"><span>0</span><span>{Math.round(scale)}</span></p>
      {/if}
      {#if view.show_avg}
        <p class="row"><span>Session avg</span><b>{num(view.avg)}</b></p>
      {/if}
      {#if view.show_low1}
        <p class="row"><span>1% low</span><b>{num(view.low1)}</b></p>
      {/if}
      {#if view.show_frame}
        <p class="row"><span>Frame</span><b>{view.frame_ms == null ? "—" : `${num(view.frame_ms)} ms`}</b></p>
      {/if}
      {#if view.show_draws}
        <p class="row"><span>Draws</span><b>{view.draws == null ? "—" : Math.round(view.draws).toLocaleString()}</b></p>
      {/if}
      {#if view.show_ram}
        <p class="row"><span>RAM</span><b>{pair(view.ram_used, view.ram_total)}</b></p>
        {#if view.style === "bars"}<i style:width="{share(view.ram_used, view.ram_total)}%"></i>{/if}
      {/if}
      {#if view.show_vram}
        <p class="row"><span>VRAM</span><b>{pair(view.vram_used, view.vram_total)}</b></p>
        {#if view.style === "bars"}<i style:width="{share(view.vram_used, view.vram_total)}%"></i>{/if}
      {/if}
      {#if view.show_game_ram}
        <p class="row"><span>This build</span><b>{view.game_ram == null ? "—" : `${gb(view.game_ram)} GB`}</b></p>
      {/if}
      {#if view.show_cpu}
        <p class="row"><span>CPU</span><b>{view.cpu == null ? "—" : `${num(view.cpu)}%`}</b></p>
        {#if view.style === "bars"}<i style:width="{view.cpu ?? 0}%"></i>{/if}
      {/if}
      {#if view.show_gpu}
        <p class="row"><span>GPU</span><b>{view.gpu == null ? "—" : `${num(view.gpu)}%`}</b></p>
        {#if view.style === "bars"}<i style:width="{view.gpu ?? 0}%"></i>{/if}
      {/if}
    </div>
  </div>
{/if}

<style>
  .hud {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: flex-start;
    justify-content: flex-start;
    padding: 12px;
    pointer-events: none;
  }
  .hud.right { justify-content: flex-end; }
  .hud.bottom { align-items: flex-end; }
  .chip {
    --ink: #f4f4f6;
    width: 220px;
    padding: 8px 12px 10px;
    border-radius: 10px;
    background: rgb(8 8 10 / 0.86);
    color: #f4f4f6;
    font-family: "Barlow Condensed", sans-serif;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.35);
  }
  .chip[data-color="green"] { --ink: #b6f2c4; }
  .chip[data-color="amber"] { --ink: #f0c36a; }
  .chip[data-color="cyan"] { --ink: #8ee7f2; }
  .fps {
    margin: 0;
    color: var(--ink);
    font-size: 42px;
    line-height: 0.95;
    font-weight: 700;
    letter-spacing: 0.02em;
  }
  .fps span {
    margin-left: 4px;
    font-size: 14px;
    font-weight: 600;
    letter-spacing: 0.14em;
    color: #b7b7c2;
  }
  .fps.mid { color: #f0c36a; }
  .fps.low { color: #ff6b78; }
  .graph {
    display: block;
    width: 100%;
    height: 36px;
    margin-top: 6px;
  }
  .graph polyline { stroke: var(--ink); }
  .scale {
    display: flex;
    justify-content: space-between;
    margin: 0;
    color: #76768a;
    font-size: 11px;
    letter-spacing: 0.08em;
  }
  .row {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    margin: 2px 0 0;
    font-size: 15px;
    letter-spacing: 0.04em;
  }
  .row span {
    color: #9b9ba6;
    text-transform: uppercase;
    font-size: 12px;
    letter-spacing: 0.12em;
  }
  .row b { font-weight: 600; color: var(--ink); }
  i {
    display: block;
    height: 3px;
    margin: 2px 0 4px;
    border-radius: 2px;
    background: var(--ink);
  }
</style>
