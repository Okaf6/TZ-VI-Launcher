<script lang="ts">
  import { Tabs } from "bits-ui";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { Readme } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import BuildHero from "$lib/components/library/BuildHero.svelte";
  import PortWatchStrip from "$lib/components/library/PortWatchStrip.svelte";
  import PlayTab from "$lib/components/library/PlayTab.svelte";
  import OverviewTab from "$lib/components/library/OverviewTab.svelte";
  import SettingsTab from "$lib/components/library/SettingsTab.svelte";
  import TzviTab from "$lib/components/library/TzviTab.svelte";
  import { isRevive, vodkaOrLarp } from "$lib/services/builds";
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
  let readme = $state<Readme | null>(null);
  let runtimes = $state(false);
  const inst = $derived(app.selected);
  const controls = $derived(inst ? hasControls(inst) : false);
  const tzvi = $derived(inst ? vodkaOrLarp(inst) || isRevive(inst) : false);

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

  const trigger = "h-8 shrink-0 rounded-lg border border-white/10 bg-white/6 px-3.5 text-[13px] font-medium whitespace-nowrap text-muted transition-colors duration-150 hover:bg-white/10 hover:text-fg data-[state=active]:border-transparent data-[state=active]:bg-accent data-[state=active]:text-white";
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
    <div class="flex h-full flex-col overflow-hidden">
      {#if !app.status?.game_ok}
        <button type="button" class="flex w-full items-center gap-2 bg-warn/10 px-8 py-2 text-left text-[12.5px] text-warn" onclick={() => app.open("settings")}>The game folder is not picked yet. Choose it in Settings.</button>
      {/if}
      <Tabs.Root bind:value={tab} class="flex min-h-0 flex-1 flex-col">
        <Tabs.List class="build-tabs sticky top-0 z-10 flex shrink-0 flex-wrap gap-1.5 overflow-visible px-4 py-2.5">
          <Tabs.Trigger value="play" class={trigger}>Play</Tabs.Trigger>
          <Tabs.Trigger value="overview" class={trigger}>Overview</Tabs.Trigger>
          <Tabs.Trigger value="mods" class={trigger}>
            Mods{#if inst.mods.length}<span class="ml-1.5 rounded bg-white/8 px-1.5 text-[10px] text-muted">{inst.mods.length}</span>{/if}
          </Tabs.Trigger>
          <Tabs.Trigger value="settings" class={trigger}>Settings</Tabs.Trigger>
          {#if tzvi}<Tabs.Trigger value="tzvi" class={trigger}>TZ-VI Settings</Tabs.Trigger>{/if}
          {#if controls}<Tabs.Trigger value="controls" class={trigger}>Controls</Tabs.Trigger>{/if}
          <Tabs.Trigger value="setup" class={trigger}>PC Setup</Tabs.Trigger>
          {#if runtimes}<Tabs.Trigger value="runtimes" class={trigger}>Runtimes</Tabs.Trigger>{/if}
          {#if readme}<Tabs.Trigger value="readme" class={trigger}>Read me</Tabs.Trigger>{/if}
        </Tabs.List>
        {#if tab !== "play"}<BuildHero {inst} />{/if}
        <div class="min-h-0 flex-1 {tab === 'play' ? 'overflow-hidden' : 'overflow-y-auto px-8 py-6'}">
          <div class="min-w-0 {tab === 'play' ? 'h-full' : ''}">
            <Tabs.Content value="play" class="h-full">
              <div class="flex h-full flex-col">
                <div class="shrink-0 px-4 pt-3"><PortWatchStrip {inst} /></div>
              <div class="grid min-h-0 flex-1 grid-cols-1 lg:grid-cols-[minmax(0,1fr)_320px]">
                <div class="flex items-end justify-center">
                  <BuildHero {inst} dock />
                </div>
                <div class="overflow-y-auto p-4">
                  <PlayTab {inst} onTab={(t) => (tab = t)} />
                </div>
              </div>
              </div>
            </Tabs.Content>
            <Tabs.Content value="overview"><OverviewTab {inst} /></Tabs.Content>
            <Tabs.Content value="settings"><SettingsTab {inst} /></Tabs.Content>
            {#if tzvi}<Tabs.Content value="tzvi"><TzviTab {inst} /></Tabs.Content>{/if}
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
