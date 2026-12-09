<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { Minus, Square, Copy, X } from "@lucide/svelte";
  import { onMount } from "svelte";

  interface Props {
    title: string;
  }
  let { title }: Props = $props();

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
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<header class="pointer-events-auto relative z-[100] flex h-9 shrink-0 items-center border-b border-line bg-raised select-none" onmousedown={down}>
  <p class="pointer-events-none flex-1 truncate px-4 text-xs font-medium text-muted">{title}</p>
  <div class="flex h-full">
    <button type="button" class="grid h-full w-11 place-items-center text-muted hover:bg-surface-2 hover:text-fg" aria-label="Minimize" onclick={() => void win.minimize()}>
      <Minus class="size-3.5" />
    </button>
    <button
      type="button"
      class="grid h-full w-11 place-items-center text-muted hover:bg-surface-2 hover:text-fg"
      aria-label={maximized ? "Restore" : "Maximize"}
      onclick={() => void win.toggleMaximize()}
    >
      {#if maximized}<Copy class="size-3" />{:else}<Square class="size-3" />{/if}
    </button>
    <button type="button" class="grid h-full w-11 place-items-center text-muted hover:bg-[#c42b1c] hover:text-white" aria-label="Close" onclick={() => void win.close()}>
      <X class="size-4" />
    </button>
  </div>
</header>
