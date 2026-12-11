<script lang="ts">
  // The files a build's own get-runtimes.ps1 lists. Each row is verified by SHA-256.
  // Install runs that script. Import copies a file only when its hash is one the script names.
  import { onMount } from "svelte";
  import { Download, FolderOpen, Import, RefreshCw } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import type { Install, RuntimeList } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  let list = $state<RuntimeList | null>(null);
  let busy = $state("");
  const job = $derived(`runtimes-${inst.id}`);
  const working = $derived(jobs.running(job));
  const progress = $derived(jobs.get(job));

  async function load() {
    list = await api.runtimeStatus(inst.id).catch(() => null);
  }

  $effect(() => {
    void inst.id;
    void changes.builds;
    void load();
  });

  onMount(() =>
    jobs.onFinish((e) => {
      if (e.id === job) void load();
    }),
  );

  async function install(component: string) {
    busy = component || "*";
    const id = await app.run(() => api.runtimeInstall(inst.id, component));
    busy = "";
    if (id) {
      jobs.begin(id, component ? "Installing" : "Installing the missing runtimes");
      toasts.show("The build's own script is downloading what is missing.", "ok");
    }
  }

  async function bring() {
    busy = "import";
    const next = await app.run(() => api.runtimeImport(inst.id));
    busy = "";
    if (next) {
      list = next;
      toasts.show("Checked that file against the script and copied it where the build looks.", "ok");
    }
  }
</script>

<section class="panel p-5">
  <div class="flex flex-wrap items-center gap-3">
    <div class="min-w-0 flex-1">
      <p class="eyebrow">Runtimes</p>
      <h2 class="font-display text-[22px] leading-none font-bold tracking-wide uppercase">
        {#if list}{list.verified}/{list.total} verified{:else}Checking{/if}
      </h2>
      <p class="mt-1 text-xs text-muted">SHA-256 from this build's own runtime script. A file that is already right is left as it is.</p>
    </div>
    <Button variant="ghost" size="sm" disabled={working} onclick={() => void load()}><RefreshCw class="size-3.5" />Recheck</Button>
    <Button variant="ghost" size="sm" busy={busy === "import"} disabled={working} onclick={() => void bring()}><Import class="size-3.5" />Import</Button>
    <Button variant="primary" size="sm" busy={busy === "*" || working} disabled={!list || list.verified === list.total} onclick={() => void install("")}>
      <Download class="size-3.5" />Install all missing
    </Button>
  </div>
  {#if working}
    <p class="mt-3 text-xs text-muted">{progress?.text || "Installing…"}</p>
  {/if}
</section>

{#if list}
  <div class="mt-3 flex flex-col gap-2">
    {#each list.parts as part (part.id)}
      {@const missing = part.files.filter((f) => !f.ok)}
      <section class="panel flex flex-wrap items-center gap-4 px-5 py-4">
        <span class="size-2 shrink-0 rounded-full {missing.length ? 'bg-warn' : 'bg-ok'}"></span>
        <div class="min-w-0 flex-1">
          <p class="font-display text-[16px] leading-tight font-bold tracking-wide uppercase">{part.label}</p>
          {#if missing.length}
            <p class="mt-1 text-xs text-warn">Missing: {missing.map((f) => f.name).join(", ")}</p>
          {:else}
            <p class="mt-1 text-xs text-ok">Verified</p>
          {/if}
        </div>
        <Button size="sm" variant={missing.length ? "primary" : "ghost"} disabled={working || !missing.length} busy={busy === part.id} onclick={() => void install(part.id)}>
          <Download class="size-3.5" />Install
        </Button>
        <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.runtimeFolder(inst.id, part.id))}><FolderOpen class="size-3.5" />Folder</Button>
      </section>
    {/each}
  </div>
{/if}
