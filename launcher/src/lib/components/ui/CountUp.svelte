<script lang="ts">
  import { Tween } from "svelte/motion";
  import { cubicOut } from "svelte/easing";

  interface Props {
    /** The number, or null for a dash. */
    value: number | null;
    decimals?: number;
    /** Milliseconds to count. */
    duration?: number;
  }
  let { value, decimals = 1, duration = 900 }: Props = $props();

  // Starts at 0 and counts to the value once shown; later changes count from where it is.
  // While a game runs it jumps straight there (html.playing: nothing in the window moves).
  const tween = new Tween(0, { duration: 0, easing: cubicOut });
  $effect(() => {
    void tween.set(value ?? 0, { duration: still() ? 0 : duration });
  });
  function still() {
    return document.documentElement.classList.contains("playing") || matchMedia("(prefers-reduced-motion: reduce)").matches;
  }
</script>

{#if value === null}—{:else}{tween.current.toFixed(decimals)}{/if}
