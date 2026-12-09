<script lang="ts">
  import { RefreshCw, Keyboard, Puzzle } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { bytes } from "$lib/services/format";
  import type { ModInfo, PwMod } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import { isLarp } from "$lib/services/builds";
  import Select from "$lib/components/ui/Select.svelte";
  import JobCard from "$lib/components/builds/JobCard.svelte";
  import ModSettings from "$lib/components/mods/ModSettings.svelte";
  import { FolderOpen } from "@lucide/svelte";
  import PortWatchMods from "$lib/components/mods/PortWatchMods.svelte";

  let catalog = $state<ModInfo[]>([]);
  let loading = $state(false);
  let target = $state<Record<string, string>>({});
  let pwForce = $state(0);

  async function load(force = false) {
    loading = true;
    catalog = (await app.run(() => api.modCatalog(force))) ?? catalog;
    loading = false;
  }

  $effect(() => {
    void changes.mods;
    void load();
    // A finished mod job changes what is installed and the tool's version.
    return jobs.onFinish((e) => {
      if (e.id.startsWith("mod-")) void load();
    });
  });

  /** Mods go into larp-family builds only (they have its mods folder and script hook). */
  const builds = $derived(app.installs.filter(isLarp).map((i) => ({ value: i.id, label: i.name })));
  const kindText: Record<ModInfo["kind"], string> = {
    beside: "Beside the build's exe",
    tree: "Into the build's bin and mods",
    shvi: "Into data\\shvi",
    tool: "Separate program",
  };

  function jobId(m: ModInfo): string {
    return m.kind === "tool" ? `mod-${m.id}` : `mod-${m.id}-${target[m.id] ?? ""}`;
  }

  /** A mod from PortWatch's list that is not in the catalog: `pw-<its PortWatch id>`. */
  const listedId = (m: PwMod) => `pw-${m.id}`;
  const listedJob = (m: PwMod) => `mod-${listedId(m)}-${target[listedId(m)] ?? builds[0]?.value ?? ""}`;
  async function installListed(m: PwMod) {
    const build = target[listedId(m)] ?? builds[0]?.value ?? "";
    if (!build) {
      toasts.show("Install a build first.", "bad");
      return;
    }
    const job = await app.run(() => api.modInstall(listedId(m), build));
    if (job) jobs.begin(job, `Getting ${m.name}`, 0);
  }

  async function install(m: ModInfo) {
    const build = m.kind === "tool" ? "" : (target[m.id] ?? builds[0]?.value ?? "");
    if (m.kind !== "tool" && !build) {
      toasts.show("Install a build first.", "bad");
      return;
    }
    const job = await app.run(() => api.modInstall(m.id, build));
    if (job) jobs.begin(job, `Getting ${m.name}`, m.size);
  }

</script>

<div class="page-glow flex h-full flex-col">
  <div class="flex items-end gap-4 px-8 pt-8 pb-5">
    <div class="flex-1">
      <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Puzzle /></span>Mods</h1>
      <p class="mt-1 max-w-2xl text-muted">
        The mods on PortWatch's Mods page. The ones the launcher can install come from their own releases, checked against the published checksum, into one build at a time.
      </p>
    </div>
    <Button variant="ghost" busy={loading} onclick={() => { pwForce += 1; void load(true); }} aria-label="Refresh"><RefreshCw class="size-3.5" /></Button>
  </div>

  <div class="min-h-0 flex-1 overflow-y-auto px-8 pb-8">
    {#if builds.length}
      <section class="panel mb-6 p-4">
        <p class="font-medium">Drop your own mods in</p>
        <p class="mt-1 text-xs text-muted">.asi and .dll files in the mods folder, and Script Hook scripts in the scripts folder. The build's Mods tab lists them with an on/off switch.</p>
        <div class="mt-3 flex flex-wrap gap-2">
          {#each app.installs.filter(isLarp) as i (i.id)}
            <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(i.id, "mods"))}><FolderOpen class="size-3.5" />{i.name} mods</Button>
            <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(i.id, "scripts"))}><FolderOpen class="size-3.5" />{i.name} scripts</Button>
          {/each}
        </div>
      </section>
    {/if}

    <PortWatchMods force={pwForce}>
      {#snippet controls(pw: PwMod)}
        {@const m = pw.catalog ? catalog.find((c) => c.id === pw.catalog) : undefined}
        {#if !pw.catalog}
          {@render listed(pw)}
        {:else if m}
          {@const inBuilds = app.installs.filter((i) => i.mods.some((r) => r.id === m.id))}
          {@const busy = jobs.running(jobId(m))}
          <div class="flex flex-col gap-2 border-t border-line pt-2.5">
            <div class="flex flex-wrap items-center gap-1.5 text-xs">
              <span class="text-faint">{kindText[m.kind]}</span>
              {#if m.keys}<span class="flex items-center gap-1 text-faint"><Keyboard class="size-3" />{m.keys}</span>{/if}
              {#if m.size}<span class="text-faint">· {bytes(m.size)}</span>{/if}
            </div>
            <div class="flex items-center gap-2">
              {#if builds.length}
                <Select class="min-w-0 flex-1" label="Build for {m.name}" value={target[m.id] ?? builds[0]?.value ?? ""} options={builds} onChange={(v) => (target[m.id] = v)} />
                <Button size="sm" variant="primary" {busy} disabled={!m.latest} onclick={() => void install(m)}>Install</Button>
                {#each inBuilds as i (i.id)}
                  <ModSettings build={i.id} modId={m.id} name={m.name} />
                {/each}
              {:else}
                <p class="text-xs text-muted">{app.installs.length ? "None of your builds takes mods. larp-family builds (LarpCity, larp-amd and their forks) do." : "Install a build first."}</p>
              {/if}
            </div>
            {#if inBuilds.length}
              <p class="text-xs text-ok">In: {inBuilds.map((i) => `${i.name} (${i.mods.find((r) => r.id === m.id)?.version ?? ""})`).join(", ")}</p>
            {/if}
            <JobCard id={jobId(m)} />
          </div>
        {/if}
      {/snippet}
    </PortWatchMods>

    {#snippet listed(pw: PwMod)}
      {@const id = listedId(pw)}
      {@const inBuilds = app.installs.filter((i) => i.mods.some((r) => r.id === id))}
      <div class="flex flex-col gap-2 border-t border-line pt-2.5">
        {#if pw.category === "launchers"}
          <p class="text-xs text-faint">A launcher of its own. Get it from its GitHub page.</p>
        {:else if !pw.release}
          <p class="text-xs text-faint">No release to install yet. Its GitHub page says how to build it.</p>
        {:else if builds.length}
          <p class="text-xs text-faint">From its newest release, checked against GitHub's sha256, into the build's mods folder.</p>
          <div class="flex items-center gap-2">
            <Select class="min-w-0 flex-1" label="Build for {pw.name}" value={target[id] ?? builds[0]?.value ?? ""} options={builds} onChange={(v) => (target[id] = v)} />
            <Button size="sm" variant="primary" busy={jobs.running(listedJob(pw))} onclick={() => void installListed(pw)}>Install</Button>
            {#each inBuilds as i (i.id)}
              <ModSettings build={i.id} modId={id} name={pw.name} />
            {/each}
          </div>
          {#if inBuilds.length}
            <p class="text-xs text-ok">In: {inBuilds.map((i) => `${i.name} (${i.mods.find((r) => r.id === id)?.version ?? ""})`).join(", ")}</p>
          {/if}
          <JobCard id={listedJob(pw)} />
        {:else}
          <p class="text-xs text-muted">{app.installs.length ? "None of your builds takes mods. larp-family builds (LarpCity, larp-amd and their forks) do." : "Install a build first."}</p>
        {/if}
      </div>
    {/snippet}
  </div>
</div>
