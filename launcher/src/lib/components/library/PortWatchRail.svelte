<script lang="ts">
  import { Check, X } from "@lucide/svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { modeOf, FEATURE_NAMES } from "$lib/services/portwatch";
  import { grouped, num } from "$lib/services/format";
  import type { Install } from "$lib/types";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  const entry = $derived(portwatch.forInstall(inst.id, inst.repo));
  const m = $derived(modeOf(entry?.pw ?? null, portwatch.rt));
  const features = $derived(
    Object.entries(entry?.pw?.features ?? {})
      .filter((x): x is [string, number] => typeof x[1] === "number")
      .sort((a, b) => b[1] - a[1]),
  );
  const vendors = $derived(Object.entries(m?.byVendor ?? {}).sort((a, b) => b[1].reports - a[1].reports));
</script>

<aside class="flex flex-col gap-5">
  {#if entry?.effort?.summary}
    <div class="panel p-4">
      <p class="eyebrow mb-2">About it, on PortWatch</p>
      <p class="text-[13px] leading-relaxed text-muted selectable">{entry.effort.summary}</p>
    </div>
  {/if}

  {#if m}
    {#if vendors.length}
      <div class="panel p-4">
        <p class="eyebrow mb-2.5">Frame rate by card</p>
        {#each vendors as [k, v] (k)}
          {@const mine = system.vendor && k.toLowerCase().includes(system.vendor)}
          <div class="flex items-center gap-2 py-1 text-[13px]">
            <span class="flex-1 {mine ? 'font-medium' : 'text-muted'}">{k}{#if mine}<span class="ml-1.5 text-[11px] text-accent-strong">your card</span>{/if}</span>
            <span class="text-[11px] text-faint">{grouped(v.reports)}</span>
            <span class="w-16 text-right font-medium tabular">{num(v.fps)} fps</span>
          </div>
        {/each}
      </div>
    {/if}

    {#if features.length}
      <div class="panel p-4">
        <p class="eyebrow mb-2.5">How the picture looks</p>
        <div class="flex flex-col gap-2">
          {#each features as [k, v] (k)}
            <div class="grid grid-cols-[88px_1fr_26px] items-center gap-2 text-xs">
              <span class="truncate text-muted">{FEATURE_NAMES[k] ?? k}</span>
              <span class="h-1.5 overflow-hidden rounded-full bg-surface-3">
                <span class="block h-full rounded-full" style:width="{Math.round(v * 100)}%" style:background={v >= 0.75 ? "var(--ok)" : v >= 0.5 ? "var(--warn)" : "var(--bad)"}></span>
              </span>
              <span class="text-right tabular text-muted">{Math.round(v * 100)}</span>
            </div>
          {/each}
        </div>
      </div>
    {/if}
  {/if}

  {#if entry?.effort?.highlights?.length || entry?.effort?.blockers?.length}
    <div class="panel p-4 text-xs">
      <p class="eyebrow mb-2.5">Good and bad</p>
      <ul class="flex flex-col gap-1.5">
        {#each (entry.effort?.highlights ?? []).slice(0, 3) as h (h)}<li class="flex gap-2"><Check class="mt-px size-3.5 shrink-0 text-ok" /><span>{h}</span></li>{/each}
        {#each (entry.effort?.blockers ?? []).slice(0, 3) as b (b)}<li class="flex gap-2 text-muted"><X class="mt-px size-3.5 shrink-0 text-bad" /><span>{b}</span></li>{/each}
      </ul>
    </div>
  {/if}

</aside>
