<script lang="ts">
  import { Settings } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import type { ModSetting } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Sheet from "$lib/components/ui/Sheet.svelte";

  interface Props {
    build: string;
    modId: string;
    name: string;
    disabled?: boolean;
  }
  let { build, modId, name, disabled = false }: Props = $props();

  let open = $state(false);
  let files = $state<ModSetting[]>([]);
  let current = $state("");
  let draft = $state("");
  let busy = $state(false);

  async function show() {
    const list = await app.run(() => api.modSettings(build, modId));
    files = list ?? [];
    current = files[0]?.rel ?? "";
    draft = files[0]?.text ?? "";
    open = true;
  }

  function pick(rel: string) {
    current = rel;
    draft = files.find((f) => f.rel === rel)?.text ?? "";
  }

  async function save() {
    if (!current) return;
    busy = true;
    const ok = await app.run(() => api.saveModSetting(build, modId, current, draft));
    busy = false;
    if (ok !== null) {
      files = files.map((f) => (f.rel === current ? { ...f, text: draft } : f));
      toasts.show("Settings saved. They apply the next time you play.", "ok");
    }
  }
</script>

<Button size="sm" variant="ghost" {disabled} onclick={() => void show()}><Settings class="size-3.5" />Settings</Button>

<Sheet bind:open title="{name} settings" description="Change these before you play. The game reads them on the next start.">
  {#if files.length === 0}
    <p class="text-muted">This mod has no settings file. Drop one into its folder, then open this again.</p>
    {#if build}
      <div class="mt-4 flex gap-2">
        <Button size="sm" onclick={() => void app.run(() => api.openBuild(build, "mods"))}>Open the mods folder</Button>
        <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(build, "scripts"))}>Open scripts</Button>
      </div>
    {/if}
  {:else}
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      {#if files.length > 1}
        <div class="flex flex-wrap gap-1.5">
          {#each files as f (f.rel)}
            <button
              type="button"
              class="rounded-md px-2 py-1 text-xs {current === f.rel ? 'bg-accent-soft text-accent-strong' : 'bg-surface-3 text-muted hover:text-fg'}"
              onclick={() => pick(f.rel)}
            >{f.rel.split("\\").pop()}</button>
          {/each}
        </div>
      {/if}
      <p class="truncate text-xs text-faint selectable">{current}</p>
      <textarea bind:value={draft} spellcheck="false" class="min-h-80 flex-1 resize-y rounded-lg border border-line bg-surface p-3 font-mono text-[12px] leading-relaxed text-fg outline-none focus:border-accent"></textarea>
      <div class="flex justify-end">
        <Button variant="primary" {busy} onclick={() => void save()}>Save</Button>
      </div>
    </div>
  {/if}
</Sheet>
