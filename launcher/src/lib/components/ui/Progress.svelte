<script lang="ts">
  interface Props {
    /** 0..1, or null for "working, unknown how far". */
    value: number | null;
    tone?: "accent" | "ok" | "bad";
    label?: string;
  }
  let { value, tone = "accent", label = "Progress" }: Props = $props();
  const fill = {
    accent: "bg-accent",
    ok: "bg-ok",
    bad: "bg-bad",
  };
</script>

<div
  role="progressbar"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={value === null ? undefined : Math.round(value * 100)}
  class="relative h-1.5 w-full overflow-hidden rounded-sm bg-white/6"
>
  {#if value === null}
    <div class="absolute inset-y-0 w-1/3 animate-[indeterminate_1.2s_ease-in-out_infinite] rounded-full {fill[tone]}"></div>
  {:else}
    <div class="relative h-full overflow-hidden rounded-full transition-[width] duration-500 ease-[var(--ease-out)] {fill[tone]}" style:width="{Math.min(100, value * 100)}%">
      {#if value < 1}<div class="progress-sheen absolute inset-0"></div>{/if}
    </div>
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
  .progress-sheen {
    background: linear-gradient(90deg, transparent, rgb(255 255 255 / 0.35), transparent) 0 0 / 50% 100% no-repeat;
    animation: sheen 1.4s linear infinite;
  }
  @keyframes sheen {
    from {
      background-position: -100% 0;
    }
    to {
      background-position: 200% 0;
    }
  }
</style>
