<script lang="ts">
  import { RefreshCw, Puzzle, FolderOpen, Check, TriangleAlert } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { PwMod } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import PortWatchMods from "$lib/components/mods/PortWatchMods.svelte";

  let pwForce = $state(0);
  const build = $derived(app.selected);

  function onThis(pw: PwMod): boolean {
    const ids = new Set([pw.catalog, `pw-${pw.id}`].filter((id): id is string => !!id));
    return !!build && build.mods.some((r) => ids.has(r.id));
  }
</script>

<div class="page-glow flex h-full flex-col">
  <div class="flex items-end gap-4 px-8 pt-8 pb-5">
    <div class="flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Puzzle /></span>Mods</h1>
      <p class="mt-1 max-w-2xl text-muted">
        {#if build}
          The mods on PortWatch, for {build.name}. Open a project's GitHub or its releases, or open this build's folders and drop files in. Installing stays on the build's own Mods tab.
        {:else}
          The mods on PortWatch. Install a build on Play, then open its folders from here.
        {/if}
      </p>
    </div>
    <Button variant="ghost" onclick={() => (pwForce += 1)} aria-label="Refresh"><RefreshCw class="size-3.5" /></Button>
  </div>

  <div class="min-h-0 flex-1 overflow-y-auto px-8 pb-8">
    <div class="mb-4 flex items-start gap-3 rounded-lg border border-bad/35 bg-bad/10 px-4 py-3 text-[13px] leading-snug text-bad">
      <TriangleAlert class="mt-0.5 size-4 shrink-0" />
      <p>This is every mod on the list. Each one is its author's, not the launcher's. Open its GitHub page and install it only if you trust it.</p>
    </div>
    {#if build}
      <section class="panel mb-6 flex flex-wrap items-center gap-3 p-4">
        <div class="min-w-0 flex-1">
          <p class="font-medium">{build.name}</p>
          <p class="mt-1 text-xs text-muted">.asi and .dll files go in the mods folder. Script Hook scripts go in the scripts folder. The build's Mods tab turns them on and off.</p>
        </div>
        <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(build.id, "mods"))}><FolderOpen class="size-3.5" />Mods folder</Button>
        <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(build.id, "scripts"))}><FolderOpen class="size-3.5" />Scripts folder</Button>
      </section>
    {/if}

    <PortWatchMods force={pwForce}>
      {#snippet controls(pw: PwMod)}
        {#if onThis(pw)}
          <p class="flex items-center gap-1.5 border-t border-line pt-2.5 text-xs text-ok"><Check class="size-3.5" />In {build?.name}</p>
        {/if}
      {/snippet}
    </PortWatchMods>
  </div>
</div>
