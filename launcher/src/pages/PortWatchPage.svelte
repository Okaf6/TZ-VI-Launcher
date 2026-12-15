<script lang="ts">
  import { RefreshCw, ExternalLink, Radar, Users, Files } from "@lucide/svelte";
  import { app } from "$lib/stores/app.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";
  import { api } from "$lib/api/commands";
  import { ago, num, pct } from "$lib/services/format";
  import { fpsOf, modeOf, onTheRace, repoName, RT_OPTIONS, scoreOf } from "$lib/services/portwatch";
  import { installArt } from "$lib/stores/images.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Segmented from "$lib/components/ui/Segmented.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";

  const totals = $derived(portwatch.data?.community?.totals ?? null);
  const top = $derived(portwatch.list.filter((e) => onTheRace(e.pw)).slice(0, 12));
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

<div class="page-glow h-full min-w-0 overflow-y-auto px-8 pt-8 pb-10">
  <div class="mb-6 flex flex-wrap items-end gap-3">
    <div class="min-w-0 flex-1">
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

    {@const lead = top[0]}
    {#if lead}
      {@const lm = modeOf(lead.pw, portwatch.rt)}
      {@const ls = scoreOf(lm)}
      <button type="button" class="panel mb-4 flex w-full flex-wrap items-center gap-4 p-5 text-left hover:border-line-strong" onclick={() => open(lead.key)}>
        <div class="min-w-0 flex-1">
          <p class="text-[12px] text-accent-strong">Closest effort to playable</p>
          <p class="mt-1 font-display text-[28px] leading-none font-bold tracking-wide uppercase">{lead.name}</p>
        </div>
        {#if ls !== null}
          <div class="min-w-40 flex-1">
            <p class="text-right font-display text-[28px] leading-none font-bold" style:color={scoreColor(ls)}>{Math.round(ls)}%</p>
            <div class="meter mt-2">
              <div class="absolute inset-y-0 left-0" style:width="{Math.max(4, Math.min(100, ls))}%" style:background-color={scoreColor(ls)}></div>
            </div>
          </div>
        {/if}
      </button>
    {/if}

    <div class="panel overflow-x-auto">
      <table class="w-full min-w-[720px] text-left text-[13px]">
        <thead>
          <tr class="border-b border-line text-[11px] font-semibold tracking-wide text-faint">
            <th class="px-4 py-3 font-semibold">#</th>
            <th class="px-3 py-3 font-semibold">Build</th>
            <th class="px-3 py-3 font-semibold">Frame rate</th>
            <th class="px-3 py-3 font-semibold">Works</th>
            <th class="px-3 py-3 font-semibold">Memory</th>
            <th class="px-4 py-3 font-semibold">Score</th>
          </tr>
        </thead>
        <tbody>
          {#each top as e, i (e.key)}
            {@const m = modeOf(e.pw, portwatch.rt)}
            {@const score = scoreOf(m)}
            {@const fps = fpsOf(m)}
            {@const range = m?.fpsRange}
            {@const installed = app.installs.some((b) => b.id === e.key || repoName(b.repo).toLowerCase() === repoName(e.repo).toLowerCase())}
            {@const vendors = Object.keys(m?.byVendor ?? {}).slice(0, 3).join(" / ")}
            <tr class="border-b border-line last:border-0 hover:bg-white/3">
              <td class="px-4 py-3 text-faint tabular">#{i + 1}</td>
              <td class="px-3 py-3">
                <button type="button" class="flex items-center gap-3 text-left" onclick={() => open(e.key)}>
                  <Cover name={e.name} art={installArt(e.key, e.repo ?? "")} class="size-9 shrink-0 rounded-md ring-1 ring-white/10" />
                  <span class="min-w-0">
                    <span class="flex items-center gap-2">
                      <span class="truncate font-semibold">{e.name}</span>
                      {#if (m?.worksShare ?? 0) >= 0.5}<span class="rounded bg-ok/15 px-1.5 py-0.5 text-[10px] font-semibold text-ok">Playable</span>{/if}
                      {#if installed}<span class="rounded bg-white/8 px-1.5 py-0.5 text-[10px] text-muted">Installed</span>{/if}
                    </span>
                    <span class="mt-0.5 block truncate text-[11px] text-faint">
                      {m?.testers != null ? `${m.testers} testers` : "No testers yet"}{vendors ? ` · ${vendors}` : ""}
                    </span>
                  </span>
                </button>
              </td>
              <td class="px-3 py-3 whitespace-nowrap tabular">
                {#if fps != null}{num(fps, 1)} FPS{:else}—{/if}
                {#if range}<span class="block text-[11px] text-faint">{num(range[0], 1)}–{num(range[1], 1)}</span>{/if}
              </td>
              <td class="px-3 py-3 tabular">{m?.worksShare != null ? pct(m.worksShare) : "—"}</td>
              <td class="px-3 py-3 whitespace-nowrap text-muted">
                {#if m?.gta?.vramGb != null || m?.gta?.ramGb != null}
                  {m?.gta?.vramGb != null ? `${num(m.gta.vramGb, 0)} GB VRAM` : ""}{m?.gta?.vramGb != null && m?.gta?.ramGb != null ? " · " : ""}{m?.gta?.ramGb != null ? `${num(m.gta.ramGb, 0)} GB RAM` : ""}
                {:else}—{/if}
              </td>
              <td class="px-4 py-3">
                {#if score !== null}
                  <div class="flex items-center gap-2">
                    <div class="meter w-28">
                      <div class="absolute inset-y-0 left-0" style:width="{Math.max(4, Math.min(100, score))}%" style:background="color-mix(in oklab, var(--accent) 80%, white)"></div>
                    </div>
                    <span class="tabular text-muted">{num(score)}</span>
                  </div>
                {:else}<span class="text-faint">—</span>{/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>
