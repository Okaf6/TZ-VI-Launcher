<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { Minus, Square, Copy, X, Search } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { app } from "$lib/stores/app.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";

  interface Props {
    title: string;
    /** A build is running: the title shows a live dot. */
    live?: boolean;
  }
  let { title, live = false }: Props = $props();

  const win = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    void win.isMaximized().then((m) => (maximized = m));
    const un = win.onResized(async () => {
      maximized = await win.isMaximized();
    });
    return () => void un.then((f) => f());
  });

  // The bar moves the window itself instead of leaning on data-tauri-drag-region alone: that
  // one stops working whenever a dialog or popover leaves pointer-events off on the page, or
  // an overlay sits over the bar. The bar keeps pointer events on and sits above the page.
  function down(e: MouseEvent) {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    if (e.detail === 2) void win.toggleMaximize();
    else void win.startDragging();
  }

  const playing = $derived(app.running ? (app.installs.find((i) => i.id === app.running)?.name ?? app.running) : null);
  const working = $derived(Object.values(jobs.map).filter((j) => !j.finished).length);
  const updates = $derived(app.installs.filter((i) => app.hasUpdate(i.id)).length);

  const btn = "grid h-full w-12 place-items-center text-muted transition-colors duration-150 hover:bg-white/8 hover:text-fg";
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class="pointer-events-auto relative z-[100] flex h-10 shrink-0 items-center select-none" onmousedown={down} title={title}>
  <div class="pointer-events-none flex min-w-0 flex-1 items-center gap-2 pl-4">
    {#if app.ready}
      <!-- What the launcher is doing, then a few figures. -->
      <span
        class="inline-flex h-6 items-center gap-1.5 rounded-full border px-2.5 text-[10.5px] font-bold tracking-[0.12em] uppercase {live ? 'border-ok/35 bg-ok/10 text-ok' : working ? 'border-accent/40 bg-accent-soft text-accent-strong' : 'border-line bg-white/3 text-muted'}"
      >
        <span class="size-1.5 rounded-full {live ? 'live-dot bg-ok' : working ? 'animate-pulse bg-accent' : 'bg-faint'}"></span>
        {live ? `Playing ${playing ?? ""}` : working ? `Working · ${working}` : "Idle"}
      </span>
      <span class="stat-chip"><span>Builds</span><b>{app.installs.length}</b></span>
      <span class="stat-chip"><span>Sessions</span><b>{app.sessions.length}</b></span>
      {#if updates}<span class="stat-chip border-accent/40!"><span>Updates</span><b class="text-accent-strong!">{updates}</b></span>{/if}
    {/if}
  </div>
  {#if app.ready}
    <!-- The search, in the middle of the bar. -->
    <button
      type="button"
      class="title-search absolute top-1/2 left-1/2 flex h-7 w-[min(460px,34vw)] -translate-x-1/2 -translate-y-1/2 items-center gap-2.5 rounded-lg border border-line bg-white/4 pr-1.5 pl-3 text-[12.5px] text-faint transition-colors duration-150 hover:border-line-strong hover:bg-white/6 hover:text-muted"
      title="Jump to a page, build, save or setting"
      onclick={() => (app.searchOpen = true)}
    >
      <Search class="size-3.5 shrink-0" />
      <span class="min-w-0 flex-1 truncate text-left">Search pages, builds, saves, settings…</span>
      <kbd class="shrink-0 rounded border border-line bg-white/5 px-1.5 text-[10px] font-bold text-faint">Ctrl K</kbd>
    </button>
  {/if}
  <div class="flex h-full">
    <button type="button" class={btn} aria-label="Minimize" onclick={() => void win.minimize()}>
      <Minus class="size-3.5" />
    </button>
    <button type="button" class={btn} aria-label={maximized ? "Restore" : "Maximize"} onclick={() => void win.toggleMaximize()}>
      {#if maximized}<Copy class="size-3" />{:else}<Square class="size-3" />{/if}
    </button>
    <button type="button" class="grid h-full w-12 place-items-center text-muted transition-colors duration-150 hover:bg-[#c42b1c] hover:text-white" aria-label="Close" onclick={() => void win.close()}>
      <X class="size-4" />
    </button>
  </div>
</header>
