<script lang="ts">
  import { Library, LayoutList, Puzzle, History, Terminal, Cpu, Settings, ArrowUpCircle, Download, Save, Radar } from "@lucide/svelte";
  import type { Component } from "svelte";
  import { app, type Route } from "$lib/stores/app.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { system } from "$lib/stores/system.svelte";
  import { installArt } from "$lib/stores/images.svelte";
  import Cover from "$lib/components/ui/Cover.svelte";

  const nav: { route: Route; label: string; icon: Component }[] = [
    { route: "library", label: "Library", icon: Library },
    { route: "builds", label: "Builds", icon: LayoutList },
    { route: "mods", label: "Mods", icon: Puzzle },
    { route: "saves", label: "Saves", icon: Save },
    { route: "sessions", label: "Sessions", icon: History },
    { route: "console", label: "Console", icon: Terminal },
    { route: "system", label: "System", icon: Cpu },
    { route: "portwatch", label: "PortWatch", icon: Radar },
    { route: "settings", label: "Settings", icon: Settings },
  ];

  const busy = $derived(Object.entries(jobs.map).filter(([, j]) => !j.finished).length);
</script>

<aside class="glass-side flex w-56 shrink-0 flex-col border-r border-line">
  <div class="flex items-center gap-2.5 px-4 pt-4 pb-3">
    <img src="/app.ico" alt="" class="size-7" />
    <div class="min-w-0">
      <p class="font-display text-sm leading-tight font-semibold">TZ-VI Launcher</p>
      <p class="text-[11px] text-faint">v{app.status?.version ?? ""}</p>
    </div>
  </div>

  <nav class="flex flex-col gap-0.5 px-2" aria-label="Pages">
    {#each nav as item (item.route)}
      {@const Icon = item.icon}
      <button
        type="button"
        aria-current={app.route === item.route || (item.route === "library" && app.route === "build") ? "page" : undefined}
        onclick={() => app.open(item.route)}
        class="group relative flex h-9 items-center gap-2.5 rounded-lg px-2.5 text-[13px] font-medium transition-colors {app.route === item.route || (item.route === 'library' && app.route === 'build')
          ? 'bg-surface-3 text-fg'
          : 'text-muted hover:bg-surface-2 hover:text-fg'}"
      >
        <Icon class="size-4 {app.route === item.route || (item.route === 'library' && app.route === 'build') ? 'text-accent-strong' : ''}" />
        <span class="flex-1 text-left">{item.label}</span>
        {#if item.route === "builds" && busy > 0}
          <span class="flex items-center gap-1 text-[11px] text-accent-strong"><Download class="size-3" />{busy}</span>
        {/if}
      </button>
    {/each}
  </nav>

  <div class="mt-5 flex min-h-0 flex-1 flex-col">
    <p class="px-4 pb-1.5 eyebrow">Installed</p>
    <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
      {#each app.installs as inst (inst.id)}
        {@const current = app.selected?.id === inst.id}
        <button
          type="button"
          onclick={() => app.openBuild(inst.id)}
          class="flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left transition-colors {current && app.route === 'build'
            ? 'bg-surface-2'
            : 'hover:bg-surface-2'}"
        >
          <Cover name={inst.name} art={installArt(inst.id, inst.repo)} class="size-8 shrink-0 rounded-md" />
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[13px] font-medium {current ? 'text-fg' : 'text-muted'}">{inst.name}</span>
            <span class="block truncate text-[11px] text-faint">{inst.version}</span>
          </span>
          {#if app.running === inst.id}
            <span class="size-2 rounded-full bg-ok" title="Running"></span>
          {:else if app.hasUpdate(inst.id)}
            <ArrowUpCircle class="size-4 text-accent-strong" aria-label="Update available" />
          {/if}
        </button>
      {:else}
        <p class="px-2 py-1 text-xs text-faint">Nothing installed yet. Pick one on Builds.</p>
      {/each}
    </div>
  </div>

  {#if app.launcherUpdate?.available}
    <button
      type="button"
      onclick={() => app.open("settings")}
      class="mx-2 mt-2 flex items-center gap-2.5 rounded-md border border-accent/40 bg-accent-soft px-3 py-2 text-left hover:border-accent"
      title="A newer TZ-VI Launcher is out on GitHub"
    >
      <ArrowUpCircle class="size-4 shrink-0 text-accent-strong" />
      <span class="min-w-0">
        <span class="block truncate text-xs font-medium">Launcher {app.launcherUpdate.tag}</span>
        <span class="block truncate text-[11px] text-muted">Update available</span>
      </span>
    </button>
  {/if}
  <button
    type="button"
    onclick={() => app.open("system")}
    class="m-2 flex items-center gap-2.5 rounded-md border border-line bg-surface px-3 py-2 text-left hover:border-line-strong"
  >
    <span
      class="size-2 shrink-0 rounded-full {system.worst === 'bad' ? 'bg-bad' : system.worst === 'warn' ? 'bg-warn' : system.worst === 'ok' ? 'bg-ok' : 'bg-surface-3'}"
    ></span>
    <span class="min-w-0">
      <span class="block truncate text-xs font-medium">{system.info?.gpu ?? "Your PC"}</span>
      <span class="block truncate text-[11px] text-faint">
        {#if system.info}{system.info.vram_gb.toFixed(0)} GB VRAM · {system.info.ram_gb.toFixed(0)} GB RAM{:else}Checking…{/if}
      </span>
    </span>
  </button>
</aside>
