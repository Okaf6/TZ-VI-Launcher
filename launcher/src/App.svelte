<script lang="ts">
  import { Tooltip } from "bits-ui";
  import { onMount } from "svelte";
  import { app } from "$lib/stores/app.svelte";
  import { system } from "$lib/stores/system.svelte";
  import TitleBar from "$lib/components/layout/TitleBar.svelte";
  import Sidebar from "$lib/components/layout/Sidebar.svelte";
  import Scene from "$lib/components/layout/Scene.svelte";
  import Toaster from "$lib/components/ui/Toaster.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import BuildPage from "./pages/BuildPage.svelte";
  import BuildsPage from "./pages/BuildsPage.svelte";
  import ModsPage from "./pages/ModsPage.svelte";
  import SessionsPage from "./pages/SessionsPage.svelte";
  import SavesPage from "./pages/SavesPage.svelte";
  import ServersPage from "./pages/ServersPage.svelte";
  import AwardsPage from "./pages/AwardsPage.svelte";
  import ConsolePage from "./pages/ConsolePage.svelte";
  import SystemPage from "./pages/SystemPage.svelte";
  import PortWatchPage from "./pages/PortWatchPage.svelte";
  import SettingsPage from "./pages/SettingsPage.svelte";
  import ThemesPage from "./pages/ThemesPage.svelte";
  import AboutPage from "./pages/AboutPage.svelte";
  import HelpPage from "./pages/HelpPage.svelte";
  import CrashPage from "./pages/CrashPage.svelte";
  import WhatsNew from "$lib/components/WhatsNew.svelte";
  import QuickJump from "$lib/components/QuickJump.svelte";
  import DiskPage from "./pages/DiskPage.svelte";
  import ExperimentalPage from "./pages/ExperimentalPage.svelte";
  import { startSpotlight } from "$lib/services/spotlight";

  onMount(() => {
    void app.init();
    void system.load().catch(() => undefined);
    // Ctrl+K anywhere opens the quick-jump search (and closes it again).
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k" && app.ready) {
        e.preventDefault();
        app.searchOpen = !app.searchOpen;
      }
    };
    window.addEventListener("keydown", onKey);
    const stop = startSpotlight();
    return () => {
      window.removeEventListener("keydown", onKey);
      stop();
    };
  });

  const title = $derived(app.running ? `TZ-VI Launcher · playing ${app.installs.find((i) => i.id === app.running)?.name ?? ""}` : "TZ-VI Launcher");
</script>

<Tooltip.Provider delayDuration={400}>
  <div class="flex h-full flex-col">
    <TitleBar {title} live={!!app.running} />
    {#if app.failed}
      <div class="grid flex-1 place-items-center">
        <div class="max-w-md text-center">
          <p class="font-display text-[21px] leading-tight font-bold tracking-wide uppercase text-bad">The launcher could not start</p>
          <p class="mt-2 text-muted selectable">{app.failed}</p>
          <Button class="mt-5" onclick={() => location.reload()}>Try again</Button>
        </div>
      </div>
    {:else if !app.ready}
      <div class="grid flex-1 place-items-center" aria-busy="true">
        <div class="flex flex-col items-center gap-4 animate-fade-in">
          <img src="/app.ico" alt="" class="size-14 rounded-xl" />
          <p class="font-display text-[22px] leading-none font-bold tracking-wide uppercase">TZ-VI <span class="text-accent-strong">Launcher</span></p>
          <span class="h-1 w-28 overflow-hidden rounded-sm bg-white/6"><span class="skeleton block h-full w-full"></span></span>
          <span class="sr-only">Loading</span>
        </div>
      </div>
    {:else}
      <div class="app-body flex min-h-0 flex-1">
        <Sidebar />
        <main class="stage min-w-0 flex-1">
          <Scene />
          {#key app.route === "build" ? `build-${app.selected?.id}` : app.route}
            <div class="h-full animate-page-in">
            {#if app.route === "library" || app.route === "build"}<BuildPage />
            {:else if app.route === "builds"}<BuildsPage />
            {:else if app.route === "mods"}<ModsPage />
            {:else if app.route === "servers"}<ServersPage />
            {:else if app.route === "saves"}<SavesPage />
            {:else if app.route === "awards"}<AwardsPage />
            {:else if app.route === "sessions"}<SessionsPage />
            {:else if app.route === "console"}<ConsolePage />
            {:else if app.route === "system"}<SystemPage />
            {:else if app.route === "portwatch"}<PortWatchPage />
            {:else if app.route === "about"}<AboutPage />
            {:else if app.route === "help"}<HelpPage />
            {:else if app.route === "crash"}<CrashPage />
            {:else if app.route === "disk"}<DiskPage />
            {:else if app.route === "themes"}<ThemesPage />
            {:else if app.route === "experimental"}<ExperimentalPage />
            {:else}<SettingsPage />{/if}
            </div>
          {/key}
        </main>
      </div>
    {/if}
  </div>
  <Toaster />
  {#if app.ready}<WhatsNew /><QuickJump />{/if}
</Tooltip.Provider>
