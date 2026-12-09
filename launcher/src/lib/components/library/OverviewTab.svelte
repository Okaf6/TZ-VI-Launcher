<script lang="ts">
  import { CircleCheck, CircleAlert, Timer, Cpu, FolderSearch } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { dateTimeOfEpoch, duration, num } from "$lib/services/format";
  import { isLarp, shaderHeapMb } from "$lib/services/builds";
  import type { Install } from "$lib/types";
  import Empty from "$lib/components/ui/Empty.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import SessionRow from "$lib/components/library/SessionRow.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  let liveFps = $state<number | null>(null);
  let samples = $state<number[]>([]);

  const running = $derived(app.running === inst.id);
  const mine = $derived(app.sessionsOf(inst.id));
  const withFps = $derived(mine.filter((s) => s.fps.avg !== null));
  const last = $derived(withFps[0] ?? null);
  const history = $derived(withFps.slice(0, 16).reverse());
  const histMax = $derived(Math.max(30, ...history.map((s) => s.fps.max ?? s.fps.avg ?? 0)));
  const played = $derived(mine.reduce((a, s) => a + (s.ended - s.started), 0));
  const larp = $derived(isLarp(inst));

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
  {#if running}
    <section class="panel relative overflow-hidden p-5">
      <div class="absolute inset-0 bg-linear-to-r from-ok/8 to-transparent"></div>
      <div class="relative flex items-center gap-8">
        <div>
          <p class="eyebrow text-ok!">Live</p>
          <p class="font-display text-5xl leading-none font-semibold tabular">{num(liveFps, 0)}<span class="ml-1.5 text-base font-medium text-muted">fps</span></p>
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
      <h3 class="font-display text-base font-semibold">Before the first start</h3>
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
      {#if mine.length}<span class="text-xs text-faint">{mine.length} sessions · {duration(played)} played</span>{/if}
    </div>
    {#if last}
      <div class="panel p-5">
        <div class="grid grid-cols-4 gap-6">
          {#each [
            { v: num(last.fps.avg), l: "Average" },
            { v: num(last.fps.median), l: "Median" },
            { v: num(last.fps.low1), l: "1 % low", hint: "The slowest 1 % of moments: stutter shows here" },
            { v: num(last.fps.low5), l: "5 % low" },
          ] as s (s.l)}
            <div title={s.hint}>
              <p class="font-display text-2xl leading-tight font-semibold tabular">{s.v}<span class="ml-1 text-xs font-medium text-muted">fps</span></p>
              <p class="text-xs text-muted">{s.l}</p>
            </div>
          {/each}
        </div>
        <p class="mt-1 text-[11px] text-faint">Last session, {dateTimeOfEpoch(last.started)}, {duration(last.ended - last.started)}.</p>

        {#if history.length > 1}
          <div class="mt-5 border-t border-line pt-4">
            <p class="mb-2 text-[11px] text-faint">Average per session, oldest to newest</p>
            <div class="flex h-20 items-end gap-1.5">
              {#each history as s (s.started)}
                <div
                  class="group relative flex-1 rounded-t bg-accent/70 transition-colors hover:bg-accent"
                  style:height="{Math.max(4, ((s.fps.avg ?? 0) / histMax) * 100)}%"
                  title="{num(s.fps.avg)} fps · {dateTimeOfEpoch(s.started)}"
                ></div>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {:else}
      <Empty title="No numbers yet" body="Play it, and the launcher reads the frame rate from the build's log: average, and the lows where it stutters." />
    {/if}
  </section>

  {#if mine.length}
    <section>
      <div class="mb-2 flex items-center">
        <h3 class="eyebrow flex-1">Recent sessions</h3>
        <Button size="sm" variant="ghost" onclick={() => app.open("sessions")}>All sessions</Button>
      </div>
      <div class="panel flex flex-col divide-y divide-line p-0!">
        {#each mine.slice(0, 5) as s (s.started)}
          <SessionRow {s} />
        {/each}
      </div>
    </section>
  {/if}
</div>
