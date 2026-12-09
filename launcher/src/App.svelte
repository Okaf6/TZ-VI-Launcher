<script lang="ts">
  import { Tooltip } from "bits-ui";
  import { onMount } from "svelte";
  import { app } from "$lib/stores/app.svelte";
  import { system } from "$lib/stores/system.svelte";
  import TitleBar from "$lib/components/layout/TitleBar.svelte";
  import Sidebar from "$lib/components/layout/Sidebar.svelte";
  import Toaster from "$lib/components/ui/Toaster.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import LibraryPage from "./pages/LibraryPage.svelte";
  import BuildPage from "./pages/BuildPage.svelte";
  import BuildsPage from "./pages/BuildsPage.svelte";
  import ModsPage from "./pages/ModsPage.svelte";
  import SessionsPage from "./pages/SessionsPage.svelte";
  import SavesPage from "./pages/SavesPage.svelte";
  import ConsolePage from "./pages/ConsolePage.svelte";
  import SystemPage from "./pages/SystemPage.svelte";
  import PortWatchPage from "./pages/PortWatchPage.svelte";
  import SettingsPage from "./pages/SettingsPage.svelte";

  onMount(() => {
    void app.init();
    void system.load().catch(() => undefined);
  });

  const title = $derived(app.running ? `TZ-VI Launcher · playing ${app.installs.find((i) => i.id === app.running)?.name ?? ""}` : "TZ-VI Launcher");
</script>

<Tooltip.Provider delayDuration={400}>
  <div class="flex h-full flex-col">
    <TitleBar {title} />
    {#if app.failed}
      <div class="grid flex-1 place-items-center">
        <div class="max-w-md text-center">
          <p class="font-display text-lg font-semibold text-bad">The launcher could not start</p>
          <p class="mt-2 text-muted selectable">{app.failed}</p>
          <Button class="mt-5" onclick={() => location.reload()}>Try again</Button>
        </div>
      </div>
    {:else if !app.ready}
      <div class="grid flex-1 place-items-center" aria-busy="true">
        <span class="size-6 animate-spin rounded-full border-2 border-accent border-t-transparent" aria-label="Loading"></span>
      </div>
    {:else}
      <div class="flex min-h-0 flex-1">
        <Sidebar />
        <main class="min-w-0 flex-1 animate-fade-in">
          {#key app.route}
            {#if app.route === "library"}<LibraryPage />
            {:else if app.route === "build"}<BuildPage />
            {:else if app.route === "builds"}<BuildsPage />
            {:else if app.route === "mods"}<ModsPage />
            {:else if app.route === "saves"}<SavesPage />
            {:else if app.route === "sessions"}<SessionsPage />
            {:else if app.route === "console"}<ConsolePage />
            {:else if app.route === "system"}<SystemPage />
            {:else if app.route === "portwatch"}<PortWatchPage />
            {:else}<SettingsPage />{/if}
          {/key}
        </main>
      </div>
    {/if}
  </div>
  <Toaster />
</Tooltip.Provider>
