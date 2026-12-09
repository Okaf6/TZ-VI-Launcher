<script lang="ts">
  import { RefreshCw, ExternalLink } from "@lucide/svelte";
  import { app } from "$lib/stores/app.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { api } from "$lib/api/commands";
  import { ago, num, pct } from "$lib/services/format";
  import { fpsOf, modeOf, scoreOf, type RtMode } from "$lib/services/portwatch";
  import { installArt } from "$lib/stores/images.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Segmented from "$lib/components/ui/Segmented.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";

  const totals = $derived(portwatch.data?.community?.totals ?? null);
  const top = $derived(portwatch.list.slice(0, 12));
  const scoreColor = (v: number) => (v >= 75 ? "var(--ok)" : v >= 50 ? "var(--warn)" : "var(--bad)");

  $effect(() => {
    if (!portwatch.data && !portwatch.loading) void portwatch.load();
  });

  function open(key: string) {
    const installed = app.installs.find((i) => i.id === key || i.repo.toLowerCase() === (portwatch.byKey(key)?.repo ?? "").toLowerCase());
    if (installed) app.openBuild(installed.id);
    else {
      app.detail = key;
      app.open("builds");
    }
  }
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <div class="mb-6 flex items-end gap-4">
    <div class="flex-1">
      <h1 class="font-display text-[28px] leading-tight font-semibold">PortWatch</h1>
      <p class="mt-1 text-muted">
        What players report: score, frame rate, how often it works, crashes.
        {#if portwatch.data}<span class="text-faint">Updated {ago(portwatch.data.age)}.</span>{/if}
      </p>
    </div>
    <Segmented
      label="Ray tracing"
      value={portwatch.rt}
      options={[
        { value: "off" as RtMode, label: "RT off" },
        { value: "on" as RtMode, label: "RT on" },
      ]}
      onChange={(v) => (portwatch.rt = v)}
    />
    <Button variant="ghost" onclick={() => void app.run(() => api.openUrl("https://portwatch-vi.xyz/"))}>Site<ExternalLink class="size-3.5" /></Button>
    <Button variant="ghost" busy={portwatch.loading} onclick={() => void portwatch.load(true)}><RefreshCw class="size-3.5" />Refresh</Button>
  </div>

  {#if portwatch.error && !portwatch.data?.community}
    <Empty title="PortWatch did not answer" body={portwatch.error} tone="bad">
      <Button onclick={() => void portwatch.load(true)}>Try again</Button>
    </Empty>
  {:else if !portwatch.data && portwatch.loading}
    <div class="grid grid-cols-3 gap-3">{#each Array(6) as _, i (i)}<div class="h-36 animate-pulse rounded-lg bg-surface"></div>{/each}</div>
  {:else}
    {#if totals}
      <section class="mb-8 grid grid-cols-2 gap-3">
        <div class="panel p-5">
          <p class="eyebrow">Testers</p>
          <p class="mt-2 font-display text-4xl font-semibold tabular">{totals.testers}</p>
          <p class="mt-1 text-xs text-muted">People who sent a report</p>
        </div>
        <div class="panel p-5">
          <p class="eyebrow">Reports</p>
          <p class="mt-2 font-display text-4xl font-semibold tabular">{totals.reports}</p>
          <p class="mt-1 text-xs text-muted">Across every build on the list</p>
        </div>
      </section>
    {/if}

    <h2 class="mb-3 eyebrow">Top builds</h2>
    <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-3">
      {#each top as e, i (e.key)}
        {@const m = modeOf(e.pw, portwatch.rt)}
        {@const score = scoreOf(m)}
        {@const installed = app.installs.some((b) => b.id === e.key || b.repo.toLowerCase() === (e.repo ?? "").toLowerCase())}
        <button type="button" class="panel flex flex-col gap-3 p-4 text-left transition-transform hover:-translate-y-0.5 hover:border-line-strong" onclick={() => open(e.key)}>
          <div class="flex items-center gap-3">
            <Cover name={e.name} art={installArt(e.key, e.repo ?? "")} class="size-10 rounded-lg" />
            <div class="min-w-0 flex-1">
              <p class="truncate font-display font-semibold">{e.name}</p>
              <p class="truncate text-xs text-faint">#{i + 1}{installed ? " · installed" : ""}</p>
            </div>
            {#if score !== null}
              <span class="font-display text-2xl font-semibold tabular" style:color={scoreColor(score)}>{Math.round(score)}</span>
            {/if}
          </div>
          <div class="grid grid-cols-3 gap-2 text-xs">
            <div><p class="text-faint">FPS</p><p class="font-medium tabular">{num(fpsOf(m), 0)}</p></div>
            <div><p class="text-faint">Works</p><p class="font-medium tabular">{m?.worksShare != null ? pct(m.worksShare) : "—"}</p></div>
            <div><p class="text-faint">Crashes / h</p><p class="font-medium tabular">{m?.crashesPerHour != null ? num(m.crashesPerHour, 1) : "—"}</p></div>
          </div>
          {#if score !== null}
            <div class="h-1.5 overflow-hidden rounded-full bg-surface-3">
              <div class="h-full rounded-full" style:width="{Math.max(4, Math.min(100, score))}%" style:background-color={scoreColor(score)}></div>
            </div>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
