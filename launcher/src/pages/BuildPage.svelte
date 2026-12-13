<script lang="ts">
  import { Tabs } from "bits-ui";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { Readme } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import BuildHero from "$lib/components/library/BuildHero.svelte";
  import PlayTab from "$lib/components/library/PlayTab.svelte";
  import OverviewTab from "$lib/components/library/OverviewTab.svelte";
  import SettingsTab from "$lib/components/library/SettingsTab.svelte";
  import ModsTab from "$lib/components/library/ModsTab.svelte";
  import ReadmeTab from "$lib/components/library/ReadmeTab.svelte";
  import ControlsTab from "$lib/components/library/ControlsTab.svelte";
  import SetupTab from "$lib/components/library/SetupTab.svelte";
  import RuntimesTab from "$lib/components/library/RuntimesTab.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { hasControls } from "$lib/services/builds";

  let tab = $state(app.takeBuildTab() ?? "play");
  // The quick-jump search can ask for a tab while this build's page is already open.
  $effect(() => {
    if (app.buildTab) tab = app.takeBuildTab() ?? tab;
  });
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
  let runtimes = $state(false);
  const inst = $derived(app.selected);
  const controls = $derived(inst ? hasControls(inst) : false);

  let loadedFor = "";
  $effect(() => {
    const id = inst?.id;
    if (!id) return;
    void changes.builds;
    if (loadedFor !== id) {
      loadedFor = id;
      readme = null;
      runtimes = false;
    }
    void api.readme(id).then((r) => {
      if (inst?.id === id) readme = r;
    }).catch(() => undefined);
    void api.runtimeStatus(id).then((r) => {
      if (inst?.id === id) runtimes = r.present;
    }).catch(() => undefined);
  });

  const trigger = "relative h-11 shrink-0 px-0.5 text-[11.5px] font-bold tracking-[0.12em] whitespace-nowrap uppercase text-faint transition-colors duration-200 hover:text-fg data-[state=active]:text-fg";
</script>

{#if !inst}
  <div class="grid h-full place-items-center px-8 text-center">
    <div class="max-w-md">
      <h2 class="section-title text-2xl">Install your first build</h2>
      <p class="mt-2 text-muted">Builds are other people's PC versions of the game. Pick one on PortWatch, or add a folder you already have.</p>
      <div class="mt-6 flex flex-wrap justify-center gap-2">
        <Button variant="primary" size="lg" onclick={() => app.open("builds")}>Browse builds</Button>
        <Button variant="secondary" size="lg" onclick={() => void app.importFolder()}>Add a folder</Button>
      </div>
    </div>
  </div>
{:else}
  {#key inst.id}
    <div class="h-full overflow-y-auto">
      {#if !app.status?.game_ok}
        <button type="button" class="flex w-full items-center gap-2 bg-warn/10 px-8 py-2 text-left text-[12.5px] text-warn" onclick={() => app.open("settings")}>The game folder is not picked yet. Choose it in Settings.</button>
      {/if}
      <BuildHero {inst} />
      <Tabs.Root bind:value={tab}>
        <Tabs.List bind:ref={list} class="build-tabs sticky top-0 z-10 flex gap-6 overflow-x-auto border-b border-line bg-[var(--stage)] px-8">
          {#if bar.width}
            <span
              aria-hidden="true"
              class="pointer-events-none absolute -bottom-px h-0.5 bg-accent transition-[left,width] duration-300 ease-[var(--ease-out)]"
              style:left="{bar.left}px"
              style:width="{bar.width}px"
            ></span>
          {/if}
          <Tabs.Trigger value="play" class={trigger}>Play</Tabs.Trigger>
          <Tabs.Trigger value="overview" class={trigger}>Overview</Tabs.Trigger>
          <Tabs.Trigger value="settings" class={trigger}>Settings</Tabs.Trigger>
          <Tabs.Trigger value="setup" class={trigger}>PC Setup</Tabs.Trigger>
          {#if runtimes}<Tabs.Trigger value="runtimes" class={trigger}>Runtimes</Tabs.Trigger>{/if}
          <Tabs.Trigger value="mods" class={trigger}>
            Mods{#if inst.mods.length}<span class="ml-1.5 rounded bg-white/8 px-1.5 text-[10px] text-muted">{inst.mods.length}</span>{/if}
          </Tabs.Trigger>
          {#if controls}<Tabs.Trigger value="controls" class={trigger}>Controls</Tabs.Trigger>{/if}
          {#if readme}<Tabs.Trigger value="readme" class={trigger}>Read me</Tabs.Trigger>{/if}
        </Tabs.List>
        <div class="px-8 py-6">
          <div class="min-w-0">
            <Tabs.Content value="play"><PlayTab {inst} onTab={(t) => (tab = t)} /></Tabs.Content>
            <Tabs.Content value="overview"><OverviewTab {inst} /></Tabs.Content>
            <Tabs.Content value="settings"><SettingsTab {inst} /></Tabs.Content>
            <Tabs.Content value="setup"><SetupTab {inst} /></Tabs.Content>
            {#if runtimes}<Tabs.Content value="runtimes"><RuntimesTab {inst} /></Tabs.Content>{/if}
            <Tabs.Content value="mods"><ModsTab {inst} /></Tabs.Content>
            {#if controls}<Tabs.Content value="controls"><ControlsTab {inst} /></Tabs.Content>{/if}
            {#if readme}<Tabs.Content value="readme"><ReadmeTab {readme} id={inst.id} /></Tabs.Content>{/if}
          </div>
        </div>
      </Tabs.Root>
    </div>
  {/key}
{/if}
