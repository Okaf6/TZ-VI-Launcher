<script lang="ts">
  interface Props {
    /** 0..1, or null for "working, unknown how far". */
    value: number | null;
    tone?: "accent" | "ok" | "bad";
    label?: string;
  }
  let { value, tone = "accent", label = "Progress" }: Props = $props();
  const fill = { accent: "bg-accent", ok: "bg-ok", bad: "bg-bad" };
</script>

<div
  role="progressbar"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={value === null ? undefined : Math.round(value * 100)}
  class="relative h-1.5 w-full overflow-hidden rounded-full bg-surface-3"
>
  {#if value === null}
    <div class="absolute inset-y-0 w-1/3 animate-[indeterminate_1.2s_ease-in-out_infinite] rounded-full {fill[tone]}"></div>
  {:else}
    <div class="h-full rounded-full transition-[width] duration-300 {fill[tone]}" style:width="{Math.min(100, value * 100)}%"></div>
  {/if}
</div>

<style>
  @keyframes -global-indeterminate {
    from {
      left: -33%;
    }
    to {
      left: 100%;
    }
  }
</style>
