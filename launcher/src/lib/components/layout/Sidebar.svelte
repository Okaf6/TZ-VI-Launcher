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
  /** Height of a row plus the gap under it (h-9 + gap-0.5): the marker moves by this. */
  const STEP = 38;

  const busy = $derived(Object.entries(jobs.map).filter(([, j]) => !j.finished).length);
  const active = $derived(nav.findIndex((n) => n.route === (app.route === "build" ? "library" : app.route)));
</script>

<aside class="flex w-56 shrink-0 flex-col">
  <div class="flex items-center gap-2.5 px-4 pt-2 pb-4">
    <img src="/app.ico" alt="" class="size-8 rounded-lg" />
    <div class="min-w-0">
      <p class="font-display text-[19px] leading-none font-bold tracking-wide uppercase">TZ-VI <span class="text-accent-strong">Launcher</span></p>
      <p class="mt-0.5 text-[10px] font-bold tracking-[0.14em] text-faint uppercase">Version {app.status?.version ?? ""}</p>
    </div>
  </div>
  <div class="mx-4 mb-3 h-px bg-line"></div>

  <nav class="relative flex flex-col gap-0.5 px-2" aria-label="Pages">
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
        class="group relative flex h-9 items-center gap-3 rounded-md px-3 text-[11.5px] font-bold tracking-[0.1em] uppercase transition-colors duration-200 {on ? 'text-fg' : 'text-muted hover:bg-white/4 hover:text-fg'}"
      >
        <Icon class="size-4 {on ? 'text-accent-strong' : 'text-muted group-hover:text-fg'}" />
        <span class="flex-1 text-left">{item.label}</span>
        {#if item.route === "builds" && busy > 0}
          <span class="flex items-center gap-1 rounded bg-accent-soft px-1.5 text-[11px] text-accent-strong"><Download class="size-3 animate-bounce" />{busy}</span>
        {/if}
      </button>
    {/each}
  </nav>

  <div class="mt-6 flex min-h-0 flex-1 flex-col">
    <p class="px-4 pb-2 eyebrow">Installed</p>
    <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-2">
      {#each app.installs as inst, n (inst.id)}
        {@const current = app.selected?.id === inst.id && app.route === "build"}
        <button
          type="button"
          onclick={() => app.openBuild(inst.id)}
          style="--i: {n}"
          class="rise group flex w-full items-center gap-2.5 rounded-lg px-2 py-1.5 text-left transition-colors duration-200 {current ? 'bg-accent/10 ring-1 ring-accent/25 ring-inset' : 'hover:bg-white/4'}"
        >
          <span class="relative shrink-0">
            <Cover name={inst.name} art={installArt(inst.id, inst.repo)} class="size-8 rounded-md ring-1 ring-white/8" />
            {#if app.running === inst.id}
              <span class="live-dot absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full border-2 border-bg bg-ok"></span>
            {/if}
          </span>
          <span class="min-w-0 flex-1">
            <span class="block truncate text-[13px] font-medium {current ? 'text-fg' : 'text-muted group-hover:text-fg'}">{inst.name}</span>
            <span class="block truncate text-[11px] text-faint">{app.running === inst.id ? "Playing now" : inst.version}</span>
          </span>
          {#if app.hasUpdate(inst.id) && app.running !== inst.id}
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
      class="spot mx-2 mt-2 flex items-center gap-2.5 overflow-hidden rounded-lg border border-accent/40 bg-accent-soft px-3 py-2 text-left transition-colors hover:border-accent"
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
    class="spot m-2 flex items-center gap-2.5 overflow-hidden rounded-lg border border-line bg-card px-3 py-2.5 text-left transition-colors hover:border-line-strong"
  >
    <span class="relative grid size-7 shrink-0 place-items-center rounded-md bg-white/5">
      <Cpu class="size-3.5 text-muted" />
      <span
        class="absolute -top-0.5 -right-0.5 size-2 rounded-full {system.worst === 'bad' ? 'bg-bad' : system.worst === 'warn' ? 'bg-warn' : system.worst === 'ok' ? 'bg-ok' : 'bg-surface-3'}"
      ></span>
    </span>
    <span class="min-w-0">
      <span class="block truncate text-xs font-medium">{system.info?.gpu.replace(/^NVIDIA GeForce |^AMD Radeon /, "") ?? "Your PC"}</span>
      <span class="block truncate text-[11px] text-faint">
        {#if system.info}{system.info.vram_gb.toFixed(0)} GB VRAM · {system.info.ram_gb.toFixed(0)} GB RAM{:else}Checking…{/if}
      </span>
    </span>
  </button>
</aside>
