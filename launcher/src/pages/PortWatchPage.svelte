<script lang="ts">
  import { RefreshCw, ExternalLink, Radar, Users, Files } from "@lucide/svelte";
  import { app } from "$lib/stores/app.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { api } from "$lib/api/commands";
  import { ago, num, pct } from "$lib/services/format";
  import { fpsOf, modeOf, repoName, RT_OPTIONS, scoreOf } from "$lib/services/portwatch";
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
    const installed = app.installs.find((i) => i.id === key || repoName(i.repo).toLowerCase() === repoName(portwatch.byKey(key)?.repo).toLowerCase());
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
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Radar /></span>PortWatch</h1>
      <p class="mt-1 text-muted">
        What players report: score, frame rate, how often it works, crashes.
        {#if portwatch.data}<span class="text-faint">Updated {ago(portwatch.data.age)}.</span>{/if}
      </p>
    </div>
    <Segmented
      label="Ray tracing"
      value={portwatch.rt}
      options={RT_OPTIONS}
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
    <div class="grid grid-cols-3 gap-3">{#each Array(6) as _, i (i)}<div class="h-36 skeleton rounded-lg"></div>{/each}</div>
  {:else}
    {#if totals}
      <section class="mb-8 grid grid-cols-2 gap-3">
        <div class="panel rise flex items-center gap-4 p-5">
          <span class="icon-well"><Users /></span>
          <div>
            <p class="eyebrow">Testers</p>
            <p class="mt-1 num text-4xl leading-none">{totals.testers}</p>
            <p class="mt-1 text-xs text-muted">People who sent a report</p>
          </div>
        </div>
        <div class="panel rise flex items-center gap-4 p-5" style="--i: 1">
          <span class="icon-well"><Files /></span>
          <div>
            <p class="eyebrow">Reports</p>
            <p class="mt-1 num text-4xl leading-none">{totals.reports}</p>
            <p class="mt-1 text-xs text-muted">Across every build on the list</p>
          </div>
        </div>
      </section>
    {/if}

    <h2 class="mb-3 eyebrow">Top builds</h2>
    <div class="grid grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-3">
      {#each top as e, i (e.key)}
        {@const m = modeOf(e.pw, portwatch.rt)}
        {@const score = scoreOf(m)}
        {@const installed = app.installs.some((b) => b.id === e.key || repoName(b.repo).toLowerCase() === repoName(e.repo).toLowerCase())}
        <button type="button" style="--i: {i + 2}" class="group panel lift rise flex flex-col gap-3 p-4 text-left hover:border-line-strong" onclick={() => open(e.key)}>
          <div class="flex items-center gap-3">
            <Cover name={e.name} art={installArt(e.key, e.repo ?? "")} class="size-11 rounded-lg ring-1 ring-white/10 transition-transform duration-300 group-hover:scale-105" />
            <div class="min-w-0 flex-1">
              <p class="truncate font-display text-[17px] leading-tight font-bold tracking-wide uppercase">{e.name}</p>
              <p class="truncate text-xs text-faint">#{i + 1}{installed ? " · installed" : ""}</p>
            </div>
            {#if score !== null}
              <span class="num grid size-12 place-items-center rounded-xl text-[22px]" style:color={scoreColor(score)} style:background="color-mix(in oklab, {scoreColor(score)} 14%, transparent)">{Math.round(score)}</span>
            {/if}
          </div>
          <div class="grid grid-cols-3 gap-2 text-xs">
            <div><p class="text-faint">FPS</p><p class="font-medium tabular">{num(fpsOf(m), 0)}</p></div>
            <div><p class="text-faint">Works</p><p class="font-medium tabular">{m?.worksShare != null ? pct(m.worksShare) : "—"}</p></div>
            <div><p class="text-faint">Crashes / h</p><p class="font-medium tabular">{m?.crashesPerHour != null ? num(m.crashesPerHour, 1) : "—"}</p></div>
          </div>
          {#if score !== null}
            <div class="meter">
              <div class="grow-x absolute inset-y-0 left-0" style="--i: {i + 2}" style:width="{Math.max(4, Math.min(100, score))}%" style:background-color={scoreColor(score)}></div>
            </div>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
</div>
