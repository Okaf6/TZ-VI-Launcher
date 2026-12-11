<script lang="ts">
  import { Play, LayoutList, Puzzle, History, Terminal, Cpu, Settings, ArrowUpCircle, Download, Save, Radar, Info, LifeBuoy, HardDrive, Palette, ChevronRight, CircleHelp } from "@lucide/svelte";
  import type { Component } from "svelte";
  import { app, type Route } from "$lib/stores/app.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { installArt } from "$lib/stores/images.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";

  const nav: { route: Route; label: string; icon: Component }[] = [
    { route: "library", label: "Play", icon: Play },
    { route: "builds", label: "Builds", icon: LayoutList },
    { route: "mods", label: "Mods", icon: Puzzle },
    { route: "saves", label: "Saves", icon: Save },
    { route: "sessions", label: "Sessions", icon: History },
    { route: "console", label: "Console", icon: Terminal },
    { route: "crash", label: "Crash helper", icon: LifeBuoy },
    { route: "system", label: "System", icon: Cpu },
    { route: "disk", label: "Disk usage", icon: HardDrive },
    { route: "portwatch", label: "PortWatch", icon: Radar },
    { route: "settings", label: "Settings", icon: Settings },
    { route: "themes", label: "Themes", icon: Palette },
    { route: "help", label: "Help", icon: CircleHelp },
    { route: "about", label: "About", icon: Info },
  ];
  /** Height of a row plus the gap under it (h-9 + gap-0.5): the marker moves by this. */
  const STEP = 38;

  const busy = $derived(Object.entries(jobs.map).filter(([, j]) => !j.finished).length);
  /** The named list starts shut. The pictures stay out, so the builds are still there. */
  let installedOpen = $state(false);

  function pickInstall(id: string) {
    const here = app.route === "library" || app.route === "build" || app.route === "mods" || app.route === "saves" || app.route === "sessions" || app.route === "console" || app.route === "crash";
    if (here) void app.select(id);
    else app.openBuild(id);
  }
  const active = $derived(nav.findIndex((n) => n.route === (app.route === "build" ? "library" : app.route)));
</script>

<aside class="app-side flex w-56 shrink-0 flex-col">
  <div class="brand flex items-center gap-2.5 px-4 pt-2 pb-4">
    <img src="/app.ico" alt="" class="size-8 rounded-lg shadow-[0_0_0_1px_rgb(255_255_255/0.1),0_10px_24px_-14px_var(--accent)]" />
    <div class="brand-text min-w-0">
      <p class="font-display text-[19px] leading-none font-bold tracking-wide uppercase">TZ-VI <span class="text-accent-strong">Launcher</span></p>
      <button type="button" class="mt-1 text-[10px] font-bold tracking-[0.14em] text-faint uppercase hover:text-fg" onclick={() => app.open("about")}>Version {app.status?.version ?? ""}</button>
    </div>
  </div>
  <div class="mx-4 mb-3 h-px bg-line"></div>

  <nav class="app-nav relative flex flex-col gap-0.5 px-2" aria-label="Pages">
    {#if active >= 0}
      <!-- The marker under the current page: it slides from row to row. -->
      <div
        class="pointer-events-none absolute inset-x-2 top-0 h-9 rounded-md bg-linear-to-r from-accent/16 to-white/3 transition-transform duration-400 ease-[var(--ease-out)]"
        style:transform="translateY({active * STEP}px)"
      >
        <span class="absolute top-1.5 bottom-1.5 left-0 w-[3px] rounded-r bg-accent"></span>
      </div>
    {/if}
    {#each nav as item, n (item.route)}
      {@const Icon = item.icon}
      {@const on = n === active}
      <button
        type="button"
        aria-current={on ? "page" : undefined}
        onclick={() => app.open(item.route)}
        class="group relative flex h-9 items-center gap-2.5 rounded-md px-2.5 text-[11.5px] font-bold tracking-[0.1em] uppercase transition-colors duration-200 {on ? 'text-fg' : 'text-muted hover:text-fg'}"
      >
        <span class="grid size-6 place-items-center rounded-md transition-all duration-200 {on ? 'bg-accent/25 text-accent-strong' : 'text-muted group-hover:bg-white/6 group-hover:text-fg'}">
          <Icon class="size-3.5 transition-transform duration-200 {on ? 'scale-110' : 'group-hover:scale-110'}" />
        </span>
        <span class="nav-label flex-1 text-left">{item.label}</span>
        {#if item.route === "builds" && busy > 0}
          <span class="flex items-center gap-1 rounded bg-accent-soft px-1.5 text-[11px] text-accent-strong"><Download class="size-3 animate-bounce" />{busy}</span>
        {/if}
      </button>
    {/each}
  </nav>

  <div class="app-installed mt-auto flex min-h-0 flex-col {installedOpen ? 'flex-1' : ''}">
    <button type="button" class="installed-label flex items-center gap-1.5 px-3 pt-2 pb-1.5 text-left" aria-expanded={installedOpen} onclick={() => (installedOpen = !installedOpen)}>
      <ChevronRight class="size-3.5 shrink-0 text-muted transition-transform duration-200 {installedOpen ? 'rotate-90' : ''}" />
      <span class="installed-words flex-1 text-[11px] font-bold tracking-[0.12em] text-fg uppercase">Installed</span>
      <span class="installed-count text-[11px] font-bold text-muted tabular">{app.installs.length}</span>
    </button>
    {#if app.installs.length === 0}
      <p class="px-3 pb-2 text-xs text-faint">Nothing installed yet. Pick one on Builds.</p>
    {:else if !installedOpen}
      <div class="flex flex-wrap gap-1.5 px-3 pb-1">
        {#each app.installs as inst (inst.id)}
          {@const current = app.selected?.id === inst.id}
          <button
            type="button"
            title={inst.name}
            aria-label={inst.name}
            aria-current={current ? "true" : undefined}
            onclick={() => pickInstall(inst.id)}
            class="relative rounded-md transition-transform duration-200 hover:scale-105 {current ? 'ring-2 ring-accent ring-offset-2 ring-offset-bg' : 'opacity-80 hover:opacity-100'}"
          >
            <Cover name={inst.name} art={installArt(inst.id, inst.repo)} class="size-9 rounded-md" />
            {#if app.running === inst.id}
              <span class="live-dot absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full border-2 border-bg bg-ok"></span>
            {:else if app.hasUpdate(inst.id)}
              <ArrowUpCircle class="absolute -top-1 -right-1 size-3.5 text-accent-strong" aria-label="Update available" />
            {/if}
          </button>
        {/each}
      </div>
      {#if app.selected}
        <p class="installed-words truncate px-3 pb-2 text-[12px] font-medium text-fg">{app.selected.name}</p>
      {/if}
    {:else}
    <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
      {#each app.installs as inst, n (inst.id)}
        {@const current = app.selected?.id === inst.id}
        <button
          type="button"
          onclick={() => pickInstall(inst.id)}
          style="--i: {n}"
          class="rise group flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left transition-colors duration-200 {current ? 'bg-accent/10 ring-1 ring-accent/25 ring-inset' : 'hover:bg-white/4'}"
        >
          <span class="relative shrink-0">
            <Cover name={inst.name} art={installArt(inst.id, inst.repo)} class="size-8 rounded-md ring-1 ring-white/8" />
            {#if app.running === inst.id}
              <span class="live-dot absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full border-2 border-bg bg-ok"></span>
            {/if}
          </span>
          <span class="side-copy min-w-0 flex-1">
            <span class="block truncate text-[13px] font-medium {current ? 'text-fg' : 'text-muted group-hover:text-fg'}">{inst.name}</span>
            <span class="block truncate text-[11px] text-faint">{app.running === inst.id ? "Playing now" : inst.version}</span>
          </span>
          {#if app.hasUpdate(inst.id) && app.running !== inst.id}
            <ArrowUpCircle class="size-4 text-accent-strong" aria-label="Update available" />
          {/if}
        </button>
      {/each}
    </div>
    {/if}
  </div>

  {#if app.launcherUpdate?.available}
    <button
      type="button"
      onclick={() => app.open("settings")}
      class="side-foot spot mx-2 mt-2 flex items-center gap-2.5 overflow-hidden rounded-lg border border-accent/40 bg-accent-soft px-3 py-2 text-left transition-colors hover:border-accent"
      title="A newer TZ-VI Launcher is out on GitHub"
    >
      <ArrowUpCircle class="size-4 shrink-0 text-accent-strong" />
      <span class="side-copy min-w-0">
        <span class="block truncate text-xs font-medium">Launcher {app.launcherUpdate.tag}</span>
        <span class="block truncate text-[11px] text-muted">Update available</span>
      </span>
    </button>
  {/if}
  <button
    type="button"
    onclick={() => app.open("system")}
    class="side-foot spot m-2 flex items-center gap-2.5 overflow-hidden rounded-lg border border-line bg-card px-3 py-2.5 text-left transition-colors hover:border-line-strong"
  >
    <span class="icon-well !size-7 !animate-none">
      <Cpu class="size-3.5" />
      <span
        class="absolute -top-0.5 -right-0.5 size-2 rounded-full {system.worst === 'bad' ? 'bg-bad' : system.worst === 'warn' ? 'bg-warn' : system.worst === 'ok' ? 'bg-ok' : 'bg-surface-3'}"
      ></span>
    </span>
    <span class="side-copy min-w-0">
      <span class="block truncate text-xs font-medium">{system.info?.gpu.replace(/^NVIDIA GeForce |^AMD Radeon /, "") ?? "Your PC"}</span>
      <span class="block truncate text-[11px] text-faint">
        {#if system.info}{system.info.vram_gb.toFixed(0)} GB VRAM · {system.info.ram_gb.toFixed(0)} GB RAM{:else}Checking…{/if}
      </span>
    </span>
  </button>
</aside>
