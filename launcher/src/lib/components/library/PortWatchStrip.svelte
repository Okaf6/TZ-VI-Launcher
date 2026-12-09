<script lang="ts">
  import CountUp from "$lib/components/ui/CountUp.svelte";
  import { Gauge, CircleCheck, Zap, MemoryStick, Users, ExternalLink, Trophy } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { fpsOf, modeOf, scoreOf, type RtMode } from "$lib/services/portwatch";
  import { ago, grouped, num } from "$lib/services/format";
  import type { Install } from "$lib/types";
  import Segmented from "$lib/components/ui/Segmented.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  $effect(() => {
    if (!portwatch.data && !portwatch.loading) void portwatch.load();
  });

  const entry = $derived(portwatch.forInstall(inst.id, inst.repo));
  const m = $derived(modeOf(entry?.pw ?? null, portwatch.rt));
  const score = $derived(scoreOf(m));
  const ranked = $derived(portwatch.list.filter((e) => scoreOf(modeOf(e.pw, portwatch.rt)) !== null));
  const rank = $derived(entry ? ranked.findIndex((e) => e.key === entry.key) + 1 : 0);
  const fps = $derived(fpsOf(m));
  const works = $derived(m?.worksShare ?? null);
  const crashes = $derived(m?.crashesPerHour ?? null);
  const vram = $derived(m?.gta?.vramGb ?? null);
  const myVram = $derived(system.info?.vram_gb ?? 0);

  const good = "var(--ok)";
  const mid = "var(--warn)";
  const bad = "var(--bad)";
  const toneOf = (v: number | null, ok: (v: number) => boolean, meh: (v: number) => boolean) =>
    v === null ? "var(--text-faint)" : ok(v) ? good : meh(v) ? mid : bad;

  const scoreTone = $derived(toneOf(score, (v) => v >= 75, (v) => v >= 50));
  const fpsTone = $derived(toneOf(fps, (v) => v >= 30, (v) => v >= 20));
  const worksTone = $derived(toneOf(works, (v) => v >= 0.75, (v) => v >= 0.5));
  const crashTone = $derived(toneOf(crashes, (v) => v < 0.5, (v) => v < 1.5));
  const vramTone = $derived(myVram && vram !== null ? (vram <= myVram * 0.9 ? good : vram <= myVram ? mid : bad) : "var(--text-faint)");

  const R = 21;
  const C = 2 * Math.PI * R;
</script>

{#snippet meter(fill: number, color: string, mark?: number)}
  <span class="meter mt-2.5">
    <span class="absolute inset-y-0 left-0 transition-[width] duration-500" style:width="{Math.max(3, Math.min(100, fill * 100))}%" style:background={color}></span>
    {#if mark !== undefined}<span class="absolute inset-y-0 w-px bg-white/40" style:left="{mark * 100}%"></span>{/if}
  </span>
{/snippet}

<section class="relative px-8 pt-2 pb-5">
  <div class="mb-3 flex items-center gap-2.5">
    <span class="grid size-6 place-items-center rounded-md bg-accent-soft"><Users class="size-3.5 text-accent-strong" /></span>
    <p class="section-title text-[17px]">PortWatch</p>
    <p class="text-xs text-faint">
      {#if m}{grouped(m.testers ?? 0)} testers · {grouped(m.reports ?? 0)} reports{/if}{#if portwatch.data} · updated {ago(portwatch.data.age)}{/if}
    </p>
    <span class="flex-1"></span>
    <button type="button" class="flex items-center gap-1 text-[11px] text-faint hover:text-accent-strong" onclick={() => void app.run(() => api.openUrl("https://portwatch-vi.xyz/#top"))}>
      portwatch-vi.xyz<ExternalLink class="size-3" />
    </button>
    <Segmented
      label="Ray tracing"
      value={portwatch.rt}
      options={[
        { value: "off" as RtMode, label: "RT off" },
        { value: "on" as RtMode, label: "RT on" },
      ]}
      onChange={(v) => (portwatch.rt = v)}
    />
  </div>

  {#if portwatch.loading && !portwatch.data}
    <div class="grid grid-cols-6 gap-3">{#each Array(6) as _, i (i)}<div class="h-[92px] skeleton rounded-lg"></div>{/each}</div>
  {:else if !entry?.pw}
    <div class="panel flex items-center gap-3 px-4 py-3 text-[13px]">
      <span class="text-muted">
        {portwatch.error ? `PortWatch did not answer: ${portwatch.error}` : "Not on PortWatch's list yet: no player reports for this build. Your own numbers are under Overview."}
      </span>
    </div>
  {:else if !m}
    <div class="panel px-4 py-3 text-[13px] text-muted">No reports with ray tracing {portwatch.rt}. Switch to see the other mode.</div>
  {:else}
    <div class="grid grid-cols-[1.25fr_repeat(4,1fr)] gap-3 max-xl:grid-cols-3">
      <!-- Score and rank -->
      <div class="stat-tile rise flex items-center gap-3.5" style="--i: 0">
        <div class="relative size-[54px] shrink-0">
          <svg viewBox="0 0 54 54" class="size-full -rotate-90">
            <circle cx="27" cy="27" r={R} fill="none" stroke="rgb(255 255 255 / 0.08)" stroke-width="5" />
            <circle cx="27" cy="27" r={R} fill="none" stroke={scoreTone} stroke-width="5" stroke-linecap="round" stroke-dasharray={C} stroke-dashoffset={C * (1 - Math.min(100, score ?? 0) / 100)} class="transition-[stroke-dashoffset] duration-1000 ease-[var(--ease-out)]" />
          </svg>
          <span class="num absolute inset-0 grid place-items-center text-[20px]"><CountUp value={score} decimals={0} /></span>
        </div>
        <div class="min-w-0">
          <p class="flex items-center gap-1.5 eyebrow"><Trophy class="size-3" />PortWatch score</p>
          {#if rank > 0}<p class="num mt-0.5 text-[26px] leading-none">#{rank}<span class="ml-1 text-xs font-normal text-muted">of {ranked.length}</span></p>{/if}
          {#if m.lab?.reached}<p class="truncate text-[11px] text-faint" title="How far players got">Gets to {m.lab.reached}</p>{/if}
        </div>
      </div>

      <div class="stat-tile rise" style="--i: 1" title="Average frame rate players report. The line marks 30 fps, the console's rate.">
        <p class="flex items-center gap-1.5 eyebrow"><Gauge class="size-3" />Frame rate</p>
        <p class="mt-1 num text-[30px] leading-none"><CountUp value={fps} decimals={0} /><span class="ml-1.5 text-[11px] font-semibold text-muted">fps</span></p>
        {#if m.fpsRange}<p class="mt-1 text-[11px] text-faint">{num(m.fpsRange[0], 0)}–{num(m.fpsRange[1], 0)} reported</p>{/if}
        {@render meter((fps ?? 0) / 60, fpsTone, 0.5)}
      </div>

      <div class="stat-tile rise" style="--i: 2" title="Share of players for whom it starts and plays">
        <p class="flex items-center gap-1.5 eyebrow"><CircleCheck class="size-3" />Works for</p>
        <p class="mt-1 num text-[30px] leading-none"><CountUp value={works === null ? null : works * 100} decimals={0} /><span class="ml-1.5 text-[11px] font-semibold text-muted">% of players</span></p>
        {@render meter(works ?? 0, worksTone)}
      </div>

      <div class="stat-tile rise" style="--i: 3" title="Crashes per hour of play, as reported. Lower is better.">
        <p class="flex items-center gap-1.5 eyebrow"><Zap class="size-3" />Crashes</p>
        <p class="mt-1 num text-[30px] leading-none"><CountUp value={crashes} /><span class="ml-1.5 text-[11px] font-semibold text-muted">an hour</span></p>
        {@render meter(1 - Math.min(1, (crashes ?? 0) / 3), crashTone)}
      </div>

      <div class="stat-tile rise" style="--i: 4" title={myVram ? `Video memory players see it use. Your card has ${num(myVram, 0)} GB.` : "Video memory players see it use"}>
        <p class="flex items-center gap-1.5 eyebrow"><MemoryStick class="size-3" />Video memory</p>
        <p class="mt-1 num text-[30px] leading-none"><CountUp value={vram} /><span class="ml-1.5 text-[11px] font-semibold text-muted">GB{myVram ? ` of your ${num(myVram, 0)}` : ""}</span></p>
        {@render meter(myVram && vram !== null ? vram / myVram : 0, vramTone)}
      </div>
    </div>
  {/if}
</section>
