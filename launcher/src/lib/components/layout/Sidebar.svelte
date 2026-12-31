<script lang="ts">
  import { DropdownMenu } from "bits-ui";
  import { Play, LayoutList, Puzzle, History, Terminal, Cpu, Settings, ArrowUpCircle, Download, Save, Trophy, Radar, Info, LifeBuoy, HardDrive, Palette, ChevronRight, CircleHelp, Plus, FolderInput, FlaskConical, Globe } from "@lucide/svelte";
  import type { Component } from "svelte";
  import { api } from "$lib/api/commands";
  import { app, type Route } from "$lib/stores/app.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { installArt } from "$lib/stores/images.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";

  const primary = $derived.by((): { route: Route; label: string; icon: Component }[] => {
    const items: { route: Route; label: string; icon: Component }[] = [{ route: "library", label: "Play", icon: Play }];
    if (app.status?.config.experimental === true) items.push({ route: "experimental", label: "Experimental", icon: FlaskConical });
    items.push(
      { route: "builds", label: "Builds", icon: LayoutList },
      { route: "mods", label: "Mods", icon: Puzzle },
      { route: "servers", label: "Servers", icon: Globe },
      { route: "saves", label: "Saves", icon: Save },
      { route: "sessions", label: "Sessions", icon: History },
    );
    return items;
  });
  const more: { route: Route; label: string; icon: Component }[] = [
    { route: "awards", label: "Achievements", icon: Trophy },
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

  const busy = $derived(Object.entries(jobs.map).filter(([, j]) => !j.finished).length);
  let installedOpen = $state(true);
  let moreOpen = $state(false);

  let dragId = $state<string | null>(null);

  function onDragStart(id: string, event: DragEvent) {
    dragId = id;
    event.dataTransfer?.setData("text/plain", id);
    if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
  }

  async function onDrop(id: string) {
    const from = dragId ?? "";
    dragId = null;
    if (!from || from === id) return;
    const ids = app.installs.map((i) => i.id);
    const a = ids.indexOf(from);
    const b = ids.indexOf(id);
    if (a < 0 || b < 0) return;
    ids.splice(a, 1);
    ids.splice(b, 0, from);
    const next = await api.reorderInstalls(ids).catch(() => null);
    if (next) app.installs = next;
  }

  function pickInstall(id: string) {
    const here = app.route === "library" || app.route === "build" || app.route === "mods" || app.route === "saves" || app.route === "awards" || app.route === "sessions" || app.route === "console" || app.route === "crash";
    if (here) void app.select(id);
    else app.openBuild(id);
  }
  let navEl = $state<HTMLElement | null>(null);
  let mark = $state(0);
  const here = $derived(app.route === "build" ? "library" : app.route);
  $effect(() => {
    if (more.some((item) => item.route === here)) moreOpen = true;
  });
  $effect(() => {
    void here;
    const btn = navEl?.querySelector<HTMLElement>("[aria-current='page']");
    mark = btn ? btn.offsetTop : 0;
  });
</script>

<aside class="app-side flex h-full max-h-full min-h-0 w-56 shrink-0 flex-col overflow-hidden">
  <div class="brand flex shrink-0 items-center gap-2.5 px-4 pt-2 pb-4">
    <img src="/app.ico" alt="" class="size-7 rounded-md ring-1 ring-white/10" />
    <div class="brand-text min-w-0">
      <p class="text-[13px] leading-none font-semibold tracking-tight">TZ-VI</p>
      <button type="button" class="mt-1 text-[11px] text-faint hover:text-fg" onclick={() => app.open("about")}>{app.status?.version ?? ""}</button>
    </div>
  </div>
  <div class="side-scroll flex min-h-0 flex-1 flex-col overflow-x-hidden overflow-y-auto">
  <div class="app-installed flex flex-col">
    <div class="installed-label flex items-center gap-1.5 px-3 pt-1 pb-1.5">
      <button type="button" class="flex min-w-0 flex-1 items-center gap-1.5 text-left" aria-expanded={installedOpen} onclick={() => (installedOpen = !installedOpen)}>
        <ChevronRight class="size-3.5 shrink-0 text-muted transition-transform duration-200 {installedOpen ? 'rotate-90' : ''}" />
        <span class="installed-words flex-1 text-[12px] font-medium">Installed</span>
        <span class="installed-count text-[11px] text-muted tabular">{app.installs.length}</span>
      </button>
      <DropdownMenu.Root>
        <DropdownMenu.Trigger class="grid size-6 place-items-center rounded-md text-muted hover:bg-white/6 hover:text-fg" aria-label="Add a build">
          <Plus class="size-3.5" />
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <DropdownMenu.Content align="start" sideOffset={6} class="z-50 w-56 rounded-lg glass-pop p-1 animate-pop-in">
            <DropdownMenu.Item class="flex h-8 cursor-default items-center gap-2.5 rounded-md px-2.5 text-[13px] outline-none data-highlighted:bg-accent/18" onSelect={() => app.open("builds")}><LayoutList class="size-4 text-muted" />From the list</DropdownMenu.Item>
            <DropdownMenu.Item class="flex h-8 cursor-default items-center gap-2.5 rounded-md px-2.5 text-[13px] outline-none data-highlighted:bg-accent/18" onSelect={() => void app.importFolder()}><FolderInput class="size-4 text-muted" />From a folder</DropdownMenu.Item>
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
    </div>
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
    <div class="px-2 pb-2">
      {#each app.installs as inst, n (inst.id)}
        {@const current = app.selected?.id === inst.id}
        <button
          type="button"
          draggable="true"
          onclick={() => pickInstall(inst.id)}
          ondragstart={(e) => onDragStart(inst.id, e)}
          ondragover={(e) => { e.preventDefault(); if (e.dataTransfer) e.dataTransfer.dropEffect = "move"; }}
          ondrop={() => void onDrop(inst.id)}
          style="--i: {n}"
          class="rise group flex w-full cursor-grab items-center gap-2.5 rounded-lg px-2 py-1.5 text-left transition-colors duration-200 active:cursor-grabbing {current ? 'bg-accent/10 ring-1 ring-accent/25 ring-inset' : 'hover:bg-white/4'} {dragId === inst.id ? 'opacity-50' : ''}"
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

  <div class="mx-3 my-2 h-px bg-line"></div>

  <nav bind:this={navEl} class="app-nav relative flex flex-col gap-0.5 px-2 pb-3" aria-label="Pages">
    <div
      class="pointer-events-none absolute inset-x-2 top-0 h-8 rounded-md bg-white/6 transition-transform duration-300 ease-[var(--ease-out)]"
      style:transform="translateY({mark}px)"
    >
      <span class="absolute top-1.5 bottom-1.5 left-0 w-[3px] rounded-r bg-accent"></span>
    </div>
    {#each primary as item (item.route)}
      {@const Icon = item.icon}
      {@const on = item.route === here}
      <button
        type="button"
        aria-current={on ? "page" : undefined}
        onclick={() => app.open(item.route)}
        title={item.label}
        class="group relative flex h-8 items-center gap-2.5 rounded-md px-2 text-[13px] font-medium transition-colors duration-150 {on ? 'text-fg' : 'text-muted hover:text-fg'}"
      >
        <span class="grid size-5 place-items-center {on ? 'text-fg' : 'text-faint group-hover:text-muted'}">
          <Icon class="size-4" />
        </span>
        <span class="nav-label flex-1 text-left">{item.label}</span>
        {#if item.route === "builds" && busy > 0}
          <span class="flex items-center gap-1 rounded bg-accent-soft px-1.5 text-[11px] text-accent-strong"><Download class="size-3 animate-bounce" />{busy}</span>
        {/if}
      </button>
    {/each}
    <button type="button" class="flex h-8 items-center gap-2.5 rounded-md px-2 text-[13px] font-medium text-muted hover:text-fg" aria-expanded={moreOpen} onclick={() => (moreOpen = !moreOpen)}>
      <ChevronRight class="size-4 text-faint transition-transform duration-200 {moreOpen ? 'rotate-90' : ''}" />
      <span class="nav-label flex-1 text-left">More</span>
    </button>
    {#if moreOpen}
      {#each more as item (item.route)}
        {@const Icon = item.icon}
        {@const on = item.route === here}
        <button
          type="button"
          aria-current={on ? "page" : undefined}
          onclick={() => app.open(item.route)}
          title={item.label}
          class="group relative flex h-8 items-center gap-2.5 rounded-md px-2 pl-8 text-[13px] font-medium transition-colors duration-150 {on ? 'text-fg' : 'text-muted hover:text-fg'}"
        >
          <span class="grid size-5 place-items-center {on ? 'text-fg' : 'text-faint group-hover:text-muted'}">
            <Icon class="size-4" />
          </span>
          <span class="nav-label flex-1 text-left">{item.label}</span>
        </button>
      {/each}
    {/if}
  </nav>
  </div>

  {#if app.launcherUpdate?.available}
    <button
      type="button"
      onclick={() => app.open("settings")}
      class="side-foot spot mx-2 mt-2 flex shrink-0 items-center gap-2.5 overflow-hidden rounded-lg border border-accent/40 bg-accent-soft px-3 py-2 text-left transition-colors hover:border-accent"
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
    class="side-foot spot m-2 flex shrink-0 items-center gap-2.5 overflow-hidden rounded-lg border border-line bg-card px-3 py-2.5 text-left transition-colors hover:border-line-strong"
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
