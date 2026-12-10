<script lang="ts">
  import { RefreshCw, CircleCheck, TriangleAlert, CircleX, Cpu } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { system } from "$lib/stores/system.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";
  import Stat from "$lib/components/ui/Stat.svelte";

  let error = $state<string | null>(null);

  async function load() {
    error = null;
    await system.load().catch((e: unknown) => (error = String(e)));
  }

  $effect(() => {
    if (!system.info && !system.loading) void load();
  });
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <div class="mb-6 flex items-end gap-4">
    <div class="flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Cpu /></span>System</h1>
      <p class="mt-1 text-muted">What this PC has, against what the builds need.</p>
    </div>
    <Button variant="ghost" busy={system.loading} onclick={() => void load()}><RefreshCw class="size-3.5" />Check again</Button>
  </div>

  {#if error}
    <Empty title="Could not read the PC" body={error} tone="bad" />
  {:else if !system.info}
    <div class="h-48 skeleton rounded-lg"></div>
  {:else}
    {@const i = system.info}
    <section class="panel mb-7 p-5">
      <p class="font-display text-[21px] leading-tight font-bold tracking-wide uppercase">{i.verdict}</p>
      <div class="mt-5 grid grid-cols-4 gap-6">
        <Stat value={i.vram_gb.toFixed(1)} unit="GB" label="Video memory" />
        <Stat value={i.ram_gb.toFixed(0)} unit="GB" label="RAM" />
        <Stat value={i.commit_gb.toFixed(0)} unit="GB" label="RAM + page file" />
        <Stat value={`${i.cores} / ${i.threads}`} label="Cores / threads" />
      </div>
    </section>

    <section class="panel mb-7 grid grid-cols-2 gap-x-8 px-5 text-[13px]">
      {#each [["Graphics card", i.gpu], ["Driver", i.driver_date ? `${i.driver} · ${i.driver_date}` : i.driver], ["Processor", i.cpu], ["Windows", i.os], ["AVX2", i.avx2 ? "Yes" : "No"]] as [k, v] (k)}
        <div class="flex justify-between gap-4 border-b border-line py-2.5"><span class="text-muted">{k}</span><span class="truncate text-right selectable">{v}</span></div>
      {/each}
    </section>

    <section class="mb-7">
      <h3 class="mb-3 eyebrow">Checks</h3>
      <div class="panel flex flex-col divide-y divide-line p-0!">
        {#each i.checks as c (c.title)}
          <div class="flex items-start gap-3 px-4 py-3">
            {#if c.level === "ok"}<CircleCheck class="mt-0.5 size-4 shrink-0 text-ok" />{:else if c.level === "warn"}<TriangleAlert class="mt-0.5 size-4 shrink-0 text-warn" />{:else}<CircleX class="mt-0.5 size-4 shrink-0 text-bad" />{/if}
            <div class="min-w-0 flex-1">
              <p class="font-medium">{c.title} <span class="ml-1 font-normal text-muted">{c.value}</span></p>
              {#if c.note}<p class="text-xs text-muted">{c.note}</p>{/if}
            </div>
          </div>
        {/each}
      </div>
    </section>

    {#if system.tools && (!system.tools.cargo || !system.tools.msvc)}
      <section class="mb-7 panel border-warn/40 p-5">
        <p class="font-display text-[21px] leading-tight font-bold tracking-wide uppercase">This PC cannot build a project from source yet</p>
        <p class="mt-1 max-w-2xl text-muted">Release zips still install. A build with no Windows file needs Rust and the C++ tools. Download both from their official pages, then check again.</p>
        <div class="mt-4 flex flex-wrap gap-2">
          {#if !system.tools.cargo}
            <Button variant="primary" onclick={() => void api.openUrl("https://rustup.rs/")}>Download Rust from rustup.rs</Button>
          {/if}
          {#if !system.tools.msvc}
            <Button variant="primary" onclick={() => void api.openUrl("https://visualstudio.microsoft.com/visual-cpp-build-tools/")}>Download the C++ build tools</Button>
          {/if}
        </div>
      </section>
    {/if}

    <section>
      <h3 class="mb-1 eyebrow">Building from source</h3>
      <p class="mb-3 text-xs text-muted">Only needed for builds with no release.</p>
      <div class="panel flex flex-col divide-y divide-line p-0! text-[13px]">
        <div class="flex items-center gap-3 px-4 py-3">
          <span class="flex-1 text-muted">Rust (cargo)</span>
          {#if system.tools?.cargo}<span>{system.tools.version || "Found"}</span>{:else}
            <span class="text-warn">Not installed</span><Button size="sm" variant="ghost" onclick={() => void api.openUrl("https://rustup.rs/")}>rustup.rs</Button>
          {/if}
        </div>
        <div class="flex items-center gap-3 px-4 py-3">
          <span class="flex-1 text-muted">C++ build tools</span>
          {#if system.tools?.msvc}<span>Found</span>{:else}
            <span class="text-warn">Not found</span>
            <Button size="sm" variant="ghost" onclick={() => void api.openUrl("https://visualstudio.microsoft.com/visual-cpp-build-tools/")}>Get them</Button>
          {/if}
        </div>
      </div>
    </section>
  {/if}
</div>
