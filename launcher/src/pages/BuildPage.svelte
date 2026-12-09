<script lang="ts">
  import { Tabs } from "bits-ui";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { Readme } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import BuildHero from "$lib/components/library/BuildHero.svelte";
  import OverviewTab from "$lib/components/library/OverviewTab.svelte";
  import SettingsTab from "$lib/components/library/SettingsTab.svelte";
  import ModsTab from "$lib/components/library/ModsTab.svelte";
  import ReadmeTab from "$lib/components/library/ReadmeTab.svelte";
  import PortWatchRail from "$lib/components/library/PortWatchRail.svelte";
  import PortWatchStrip from "$lib/components/library/PortWatchStrip.svelte";
  import { portwatch } from "$lib/stores/portwatch.svelte";

  let tab = $state("overview");
  let list = $state<HTMLElement | null>(null);
  /** Where the underline sits: under the active tab, sliding when it changes. */
  let bar = $state({ left: 0, width: 0 });
  $effect(() => {
    void tab;
    void readme;
    const el = list?.querySelector<HTMLElement>('[data-state="active"]');
    if (el) bar = { left: el.offsetLeft, width: el.offsetWidth };
  });
  let readme = $state<Readme | null>(null);
  const inst = $derived(app.selected);
  /** The side column only when PortWatch has more to say than the strip shows. */
  const pwEntry = $derived(inst ? portwatch.forInstall(inst.id, inst.repo) : null);
  const rail = $derived(!!(pwEntry?.pw || pwEntry?.effort?.summary || pwEntry?.effort?.highlights?.length || pwEntry?.effort?.blockers?.length));

  $effect(() => {
    const id = inst?.id;
    readme = null;
    if (id) void api.readme(id).then((r) => (readme = r)).catch(() => undefined);
  });

  const trigger = "relative h-11 px-0.5 text-[11.5px] font-bold tracking-[0.12em] uppercase text-faint transition-colors duration-200 hover:text-fg data-[state=active]:text-fg";
</script>

{#if !inst}
  <div class="grid h-full place-items-center">
    <Button variant="primary" onclick={() => app.open("library")}>Back to the Library</Button>
  </div>
{:else}
  {#key inst.id}
    <div class="h-full overflow-y-auto">
      <BuildHero {inst} />
      <PortWatchStrip {inst} />
      <Tabs.Root bind:value={tab}>
        <Tabs.List bind:ref={list} class="sticky top-0 z-10 flex gap-7 border-b border-line bg-[var(--stage)] px-8">
          <span
            aria-hidden="true"
            class="pointer-events-none absolute -bottom-px h-0.5 bg-accent transition-[left,width] duration-300 ease-[var(--ease-out)]"
            style:left="{bar.left}px"
            style:width="{bar.width}px"
          ></span>
          <Tabs.Trigger value="overview" class={trigger}>Overview</Tabs.Trigger>
          <Tabs.Trigger value="settings" class={trigger}>Settings</Tabs.Trigger>
          <Tabs.Trigger value="mods" class={trigger}>
            Mods{#if inst.mods.length}<span class="ml-1.5 rounded bg-white/8 px-1.5 text-[10px] text-muted">{inst.mods.length}</span>{/if}
          </Tabs.Trigger>
          {#if readme}<Tabs.Trigger value="readme" class={trigger}>Read me</Tabs.Trigger>{/if}
        </Tabs.List>
        <div class="grid gap-7 px-8 py-6 {rail ? 'grid-cols-[minmax(0,1fr)_340px] max-lg:grid-cols-1' : 'grid-cols-1'}">
          <div class="min-w-0">
            <Tabs.Content value="overview" class="animate-page-in"><OverviewTab {inst} /></Tabs.Content>
            <Tabs.Content value="settings" class="animate-page-in"><SettingsTab {inst} /></Tabs.Content>
            <Tabs.Content value="mods" class="animate-page-in"><ModsTab {inst} /></Tabs.Content>
            {#if readme}<Tabs.Content value="readme" class="animate-page-in"><ReadmeTab {readme} id={inst.id} /></Tabs.Content>{/if}
          </div>
          {#if rail}<PortWatchRail {inst} />{/if}
        </div>
      </Tabs.Root>
    </div>
  {/key}
{/if}
