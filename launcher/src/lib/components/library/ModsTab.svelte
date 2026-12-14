<script lang="ts">
  import { FolderOpen, Trash2, ArrowUpCircle, Plus } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { bytes, dateTimeOfEpoch } from "$lib/services/format";
  import type { BuildMods, Install } from "$lib/types";
  import Switch from "$lib/components/ui/Switch.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";
  import Empty from "$lib/components/ui/Empty.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";
  import ModSettings from "$lib/components/mods/ModSettings.svelte";
  import ModProfilesBar from "$lib/components/library/ModProfilesBar.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  let mods = $state<BuildMods | null>(null);
  /** Bumped when a single file is switched, so the profile bar reads which one is active. */
  let stamp = $state(0);
  let removing = $state<string | null>(null);
  let confirmOpen = $state(false);
  const running = $derived(app.running === inst.id);
  const modUpdates = $derived(Object.fromEntries(app.updates[inst.id]?.mods ?? []));

  async function load() {
    mods = await app.run(() => api.buildMods(inst.id));
  }

  $effect(() => {
    void inst.id;
    void inst.mods.length;
    void changes.mods;
    void load();
  });

  async function toggle(rel: string, on: boolean) {
    const m = await app.run(() => api.setModFile(inst.id, rel, on));
    if (m) {
      mods = m;
      stamp++;
    }
  }

  async function update(modId: string) {
    const job = await app.run(() => api.modInstall(modId, inst.id));
    if (job) jobs.begin(job, `Updating ${modId}`);
  }

  async function uninstall(modId: string) {
    const ok = await app.run(() => api.modUninstall(modId, inst.id));
    if (ok === null) return;
    toasts.show("Mod removed.", "ok");
    await app.refreshInstalls();
    await load();
  }

  const shvi = $derived(mods?.files.filter((f) => f.place === "shvi") ?? []);
  const loose = $derived(mods?.files.filter((f) => f.place === "mods") ?? []);
  const beside = $derived(mods?.files.filter((f) => f.place === "beside") ?? []);
</script>

{#snippet fileList(title: string, about: string, files: NonNullable<typeof mods>["files"])}
  <section>
    <h3 class="mb-1 eyebrow">{title}</h3>
    <p class="mb-3 text-xs text-muted">{about}</p>
    <div class="panel flex flex-col divide-y divide-line p-0!">
      {#each files as f (f.rel)}
        <div class="flex items-center gap-3 px-4 py-2.5">
          <div class="min-w-0 flex-1">
            <p class="truncate font-medium {f.on ? '' : 'text-muted'}">{f.name}</p>
            <p class="truncate text-xs text-faint">{f.rel} · {bytes(f.size)}{f.from ? ` · from ${f.from}` : ""}</p>
          </div>
          <Switch label="Turn {f.name} on" checked={f.on} disabled={running} onChange={(v) => void toggle(f.rel, v)} />
        </div>
      {:else}
        <p class="px-4 py-3 text-muted">None.</p>
      {/each}
    </div>
  </section>
{/snippet}

<div class="flex flex-col gap-8">
  {#if !mods}
    <div class="h-32 skeleton rounded-lg"></div>
  {:else if !mods.supports}
    <Empty title="This build has no mod support" body="Mods here follow the larp layout (a mods folder and data\shvi). This build is not one of those." />
  {:else}
    {#if mods.files.length}
      <ModProfilesBar {inst} {stamp} onFiles={(m) => (mods = m)} />
    {/if}
    <section>
      <div class="mb-1 flex items-center gap-2">
        <h3 class="flex-1 eyebrow">Installed by the launcher</h3>
        <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(inst.id, "mods"))}><FolderOpen class="size-3.5" />Mods folder</Button>
        <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(inst.id, "scripts"))}><FolderOpen class="size-3.5" />Scripts</Button>
        <ModSettings build={inst.id} modId="" name="Your mods" />
        <Button size="sm" onclick={() => app.open("mods")}><Plus class="size-3.5" />Add mods</Button>
      </div>
      <p class="mb-3 text-xs text-muted">From the Mods page. Updating keeps your other files; removing takes back only what it added.</p>
      <div class="panel flex flex-col divide-y divide-line p-0!">
        {#each inst.mods as rec (rec.id)}
          {@const latest = modUpdates[rec.id]}
          {@const busy = jobs.running(`mod-${rec.id}-${inst.id}`)}
          <div class="flex items-center gap-3 px-4 py-2.5">
            <div class="min-w-0 flex-1">
              <p class="flex items-center gap-2 font-medium">
                {rec.name ?? rec.id}
                {#if latest}<Badge tone="accent"><ArrowUpCircle class="size-3" />{latest}</Badge>{/if}
              </p>
              <p class="truncate text-xs text-faint">{rec.version} · {rec.files.length} files · {dateTimeOfEpoch(rec.installed)}</p>
            </div>
            <ModSettings build={inst.id} modId={rec.id} name={rec.name ?? rec.id} disabled={running} />
            {#if latest}
              <Button size="sm" variant="primary" {busy} disabled={running} onclick={() => void update(rec.id)}>Update</Button>
            {/if}
            <Button
              size="sm"
              variant="danger"
              disabled={running || busy}
              onclick={() => {
                removing = rec.id;
                confirmOpen = true;
              }}><Trash2 class="size-3.5" /></Button
            >
          </div>
        {:else}
          <p class="px-4 py-3 text-muted">None yet. Menyoo, Kerosene and Script Hook VI are on the Mods page.</p>
        {/each}
      </div>
    </section>

    {#if beside.length}
      {@render fileList("Beside the program", "Loaded next to the program. Menyoo is dxgi.dll. Off renames it to .off. A mod profile leaves these as they are.", beside)}
    {/if}

    {@render fileList("Mods folder", "Every .asi and .dll in the build's mods folder. Off renames a file to .off, so the build skips it.", loose)}

    {#if mods.shvi || shvi.length}
      {@render fileList(
        "Script Hook VI scripts",
        mods.natives
          ? "Scripts in data\\shvi\\scripts. Off moves one to scripts-off."
          : "Scripts in data\\shvi\\scripts. Script Hook VI also needs natives.txt in data\\shvi, which it does not ship.",
        shvi,
      )}
    {/if}
  {/if}
</div>

<Confirm
  bind:open={confirmOpen}
  title="Remove {removing ?? ''}?"
  body="Takes out the files this mod added to {inst.name}. Other mods and your settings stay."
  action="Remove"
  danger
  onConfirm={() => removing && void uninstall(removing)}
/>
