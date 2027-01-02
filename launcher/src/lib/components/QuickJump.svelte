<script lang="ts">
  // Ctrl+K: jump to any page, build (and its tabs), save or setting, or run a few actions.
  // Everything is matched here, on the PC: nothing is sent anywhere.
  import { Dialog } from "bits-ui";
  import {
    Search, CornerDownLeft, Play, LayoutList, Puzzle, History, Terminal, Cpu, Settings, Save, Trophy, Radar, Info, LifeBuoy, HardDrive, Boxes, PowerOff, Sparkles, SlidersHorizontal, Keyboard, FolderOpen, Gamepad2, Palette, CircleHelp, FlaskConical, Globe,
  } from "@lucide/svelte";
  import type { Component } from "svelte";
  import { api } from "$lib/api/commands";
  import { app, type Route } from "$lib/stores/app.svelte";
  import { hasControls, isLarp, isRevive, vodkaOrLarp } from "$lib/services/builds";
  import type { SaveInfo } from "$lib/types";

  interface Item {
    id: string;
    title: string;
    hint: string;
    group: "Pages" | "Builds" | "Actions" | "Saves" | "Settings";
    icon: Component;
    /** More words it is found by. */
    words?: string;
    run: () => void;
  }

  let query = $state("");
  let at = $state(0);
  let saves = $state<SaveInfo[]>([]);
  let input = $state<HTMLInputElement | null>(null);
  let list = $state<HTMLElement | null>(null);

  const PAGES: { route: Route; title: string; icon: Component; words: string }[] = [
    { route: "library", title: "Play", icon: Play, words: "home start library jump back" },
    { route: "builds", title: "Builds", icon: LayoutList, words: "install download update releases" },
    { route: "mods", title: "Mods", icon: Puzzle, words: "plugins addons dll" },
    { route: "servers", title: "Servers", icon: Globe, words: "multiplayer online americasm join play together" },
    { route: "saves", title: "Saves", icon: Save, words: "save games backups import export" },
    { route: "awards", title: "Achievements", icon: Trophy, words: "gamerscore unlocked awards xbox list" },
    { route: "sessions", title: "Sessions", icon: History, words: "fps frame rate history played" },
    { route: "console", title: "Console", icon: Terminal, words: "log output errors" },
    { route: "crash", title: "Crash helper", icon: LifeBuoy, words: "crash error exit code fix help" },
    { route: "system", title: "System", icon: Cpu, words: "pc specs gpu cpu ram driver" },
    { route: "portwatch", title: "PortWatch", icon: Radar, words: "scores testers reports" },
    { route: "disk", title: "Disk usage", icon: HardDrive, words: "space storage size clean cache free" },
    { route: "settings", title: "Settings", icon: Settings, words: "options preferences" },
    { route: "themes", title: "Themes", icon: Palette, words: "theme colour color look layout night paper harbor" },
    { route: "help", title: "Help", icon: CircleHelp, words: "controller pad xbox turtle beach ghost xinput joy stick fix faq steam shortcut" },
    { route: "about", title: "About", icon: Info, words: "version credits release notes changelog" },
  ];

  const SETTINGS: { key: string; title: string; words: string }[] = [
    { key: "settings-game", title: "Game folder", words: "game files path pick console picture series s x controls" },
    { key: "settings-setups", title: "Setups", words: "save load share setup" },
    { key: "settings-source", title: "Building from source", words: "rust cargo c++ build tools visual studio" },
    { key: "settings-launcher", title: "Launcher settings", words: "minimize while playing data folder version updates" },
  ];

  const items = $derived.by((): Item[] => {
    const pages = app.status?.config.experimental === true
      ? [...PAGES, { route: "experimental" as Route, title: "Experimental", icon: FlaskConical, words: "experimental menu tz-vi vicehook test" }]
      : PAGES;
    const out: Item[] = pages.map((p) => ({ id: `page-${p.route}`, title: p.title, hint: "Page", group: "Pages" as const, icon: p.icon, words: p.words, run: () => app.open(p.route) }));
    for (const i of app.installs) {
      out.push({ id: `build-${i.id}`, title: i.name, hint: `${i.version} · build`, group: "Builds", icon: Boxes, words: `${i.repo} build open`, run: () => app.openBuild(i.id) });
      out.push({ id: `build-${i.id}-settings`, title: `${i.name} · Settings`, hint: "Build tab", group: "Builds", icon: SlidersHorizontal, words: "picture graphics options launch", run: () => app.openBuild(i.id, "settings") });
      if (vodkaOrLarp(i) || isRevive(i)) out.push({ id: `build-${i.id}-tzvi`, title: `${i.name} · TZ-VI Settings`, hint: "Build tab", group: "Builds", icon: SlidersHorizontal, words: "simulation patch slow motion cap vodka larp revive fixes", run: () => app.openBuild(i.id, "tzvi") });
      out.push({ id: `build-${i.id}-setup`, title: `${i.name} · PC Setup`, hint: "Build tab", group: "Builds", icon: SlidersHorizontal, words: "pc setup driver vram hags pagefile gpu", run: () => app.openBuild(i.id, "setup") });
      out.push({ id: `build-${i.id}-mods`, title: `${i.name} · Mods`, hint: "Build tab", group: "Builds", icon: Puzzle, words: "mod profiles", run: () => app.openBuild(i.id, "mods") });
      if (hasControls(i) || isLarp(i)) out.push({ id: `build-${i.id}-controls`, title: `${i.name} · Controls`, hint: "Build tab", group: "Builds", icon: Keyboard, words: "keys key bindings keyboard mouse", run: () => app.openBuild(i.id, "controls") });
      out.push({ id: `play-${i.id}`, title: `Play ${i.name}`, hint: app.running ? "A game is running" : "Start", group: "Actions", icon: Gamepad2, words: "start launch run", run: () => void app.play(i.id) });
      out.push({ id: `nomods-${i.id}`, title: `Play ${i.name} without mods`, hint: "Start", group: "Actions", icon: PowerOff, words: "vanilla no mods start", run: () => void app.play(i.id, true) });
      out.push({ id: `notes-${i.id}`, title: `${i.name} release notes`, hint: "Changelog", group: "Actions", icon: Sparkles, words: "changelog whats new", run: () => void app.showNotes(i.id) });
      out.push({ id: `disk-${i.id}`, title: `${i.name} disk usage`, hint: "Disk usage", group: "Actions", icon: HardDrive, words: "space size clean cache", run: () => app.jump("disk", `disk-${i.id}`) });
    }
    out.push({ id: "notes-launcher", title: "Launcher release notes", hint: "About", group: "Actions", icon: Sparkles, words: "changelog whats new", run: () => { app.notesAsk = true; app.open("about"); } });
    out.push({ id: "open-root", title: "Open the launcher's folder", hint: "Explorer", group: "Actions", icon: FolderOpen, words: "folder files explorer data", run: () => void app.run(() => api.openRoot()) });
    for (const s of SETTINGS) out.push({ id: s.key, title: s.title, hint: "Settings", group: "Settings", icon: Settings, words: s.words, run: () => app.jump("settings", s.key) });
    for (const s of saves) out.push({ id: `save-${s.id}`, title: s.name, hint: s.id.startsWith("kept:") ? "Your save" : "Comes with the launcher", group: "Saves", icon: Save, words: "save", run: () => app.jump("saves", `save-${s.id}`) });
    return out;
  });

  /** Every word must be found; a title that starts with the query comes first. */
  function score(i: Item, words: string[]): number {
    const title = i.title.toLowerCase();
    const all = `${title} ${i.hint.toLowerCase()} ${i.words ?? ""}`;
    if (!words.every((w) => all.includes(w))) return -1;
    let s = 0;
    const q = words.join(" ");
    if (title === q) s += 100;
    if (title.startsWith(q)) s += 50;
    for (const w of words) if (title.includes(w)) s += 10;
    if (i.group === "Pages") s += 3;
    return s;
  }

  const shown = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) {
      // Nothing typed: the pages, then the builds' own pages.
      return items.filter((i) => i.group === "Pages" || (i.group === "Builds" && i.id.split("-").length === 2));
    }
    return items
      .map((i) => ({ i, s: score(i, words) }))
      .filter((x) => x.s >= 0)
      .sort((a, b) => b.s - a.s)
      .slice(0, 40)
      .map((x) => x.i);
  });

  // In the order shown: grouped, groups in the order their best match came.
  const groups = $derived.by(() => {
    const map = new Map<string, Item[]>();
    for (const i of shown) map.set(i.group, [...(map.get(i.group) ?? []), i]);
    return [...map.entries()];
  });
  const flat = $derived(groups.flatMap(([, g]) => g));
  const current = $derived(flat[at]);

  $effect(() => {
    void query;
    at = 0;
  });

  $effect(() => {
    if (!app.searchOpen) return;
    query = "";
    void api
      .saves(app.selected?.id ?? null)
      .then((v) => (saves = [...v.kept, ...v.builtin]))
      .catch(() => (saves = []));
  });

  $effect(() => {
    void at;
    list?.querySelector<HTMLElement>(`[data-k="${at}"]`)?.scrollIntoView({ block: "nearest" });
  });

  function choose(i: Item | undefined) {
    if (!i) return;
    app.searchOpen = false;
    i.run();
  }

  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      at = flat.length ? (at + 1) % flat.length : 0;
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      at = flat.length ? (at - 1 + flat.length) % flat.length : 0;
    } else if (e.key === "Enter") {
      e.preventDefault();
      choose(current);
    }
  }
</script>

<Dialog.Root bind:open={app.searchOpen}>
  <Dialog.Portal>
    <Dialog.Overlay class="overlay fixed inset-0 z-[150] animate-fade-in" />
    <Dialog.Content
      class="fixed top-[14vh] left-1/2 z-[150] flex max-h-[68vh] w-[620px] max-w-[calc(100vw-4rem)] -translate-x-1/2 flex-col overflow-hidden rounded-xl glass-pop outline-none animate-[pop-in_200ms_var(--ease-out)]"
      onOpenAutoFocus={(e) => {
        e.preventDefault();
        input?.focus();
      }}
    >
      <Dialog.Title class="sr-only">Quick jump</Dialog.Title>
      <Dialog.Description class="sr-only">Type to find a page, build, save or setting. Arrow keys choose, Enter opens.</Dialog.Description>
      <label class="flex shrink-0 items-center gap-3 border-b border-line px-4">
        <Search class="size-4 shrink-0 text-muted" />
        <input
          bind:this={input}
          bind:value={query}
          onkeydown={key}
          class="h-13 min-w-0 flex-1 bg-transparent text-[15px] outline-none placeholder:text-faint"
          placeholder="Jump to a page, build, save or setting…"
          aria-label="Search"
          role="combobox"
          aria-expanded="true"
          aria-controls="quick-jump-list"
          aria-activedescendant={current ? `qj-${current.id}` : undefined}
          spellcheck="false"
          autocomplete="off"
        />
        <kbd class="rounded border border-line bg-white/5 px-1.5 py-0.5 text-[10px] font-bold text-faint">Esc</kbd>
      </label>
      <div bind:this={list} id="quick-jump-list" role="listbox" class="min-h-0 flex-1 overflow-y-auto p-2">
        {#if flat.length === 0}
          <p class="px-3 py-8 text-center text-[13px] text-muted">Nothing matches “{query}”.</p>
        {:else}
          {#each groups as [name, group] (name)}
            <p class="px-2.5 pt-2 pb-1 text-[10px] font-bold tracking-[0.14em] text-faint uppercase">{name}</p>
            {#each group as i (i.id)}
              {@const k = flat.indexOf(i)}
              {@const Icon = i.icon}
              <button
                type="button"
                id="qj-{i.id}"
                role="option"
                aria-selected={k === at}
                data-k={k}
                class="flex h-10 w-full items-center gap-3 rounded-md px-2.5 text-left transition-colors {k === at ? 'bg-accent/18 text-fg' : 'text-muted'}"
                onpointermove={() => (at = k)}
                onclick={() => choose(i)}
              >
                <span class="grid size-6 shrink-0 place-items-center rounded-md {k === at ? 'bg-accent/25 text-accent-strong' : 'bg-white/5'}"><Icon class="size-3.5" /></span>
                <span class="min-w-0 flex-1 truncate text-[13px] font-medium {k === at ? 'text-fg' : 'text-fg/85'}">{i.title}</span>
                <span class="shrink-0 text-[11px] text-faint">{i.hint}</span>
                {#if k === at}<CornerDownLeft class="size-3.5 shrink-0 text-accent-strong" />{/if}
              </button>
            {/each}
          {/each}
        {/if}
      </div>
      <div class="flex shrink-0 items-center gap-4 border-t border-line bg-black/20 px-4 py-2 text-[11px] text-faint">
        <span><kbd class="kbd">↑</kbd> <kbd class="kbd">↓</kbd> choose</span>
        <span><kbd class="kbd">Enter</kbd> open</span>
        <span class="flex-1"></span>
        <span><kbd class="kbd">Ctrl</kbd> <kbd class="kbd">K</kbd> anywhere</span>
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

<style>
  .kbd {
    display: inline-block;
    min-width: 1.25rem;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: rgb(255 255 255 / 0.05);
    padding: 0 4px;
    text-align: center;
    font-size: 10px;
    font-weight: 700;
  }
</style>
