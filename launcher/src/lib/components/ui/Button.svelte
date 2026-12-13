<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  type Variant = "primary" | "secondary" | "ghost" | "danger";
  type Size = "sm" | "md" | "lg";

  interface Props extends HTMLButtonAttributes {
    variant?: Variant;
    size?: Size;
    busy?: boolean;
    children: Snippet;
  }

  let { variant = "secondary", size = "md", busy = false, disabled, class: extra = "", children, ...rest }: Props = $props();

  const variants: Record<Variant, string> = {
    primary: "btn-primary",
    secondary: "bg-white/4 text-fg border-line-strong hover:bg-white/8 hover:border-white/20",
    ghost: "bg-transparent text-muted border-transparent hover:bg-white/5 hover:text-fg",
    danger: "bg-bad/6 text-bad border-bad/30 hover:bg-bad/14 hover:border-bad/60",
  };
  const sizes: Record<Size, string> = {
    sm: "h-7 px-2.5 text-xs gap-1.5",
    md: "h-8 px-3 text-[13px] gap-2",
    lg: "h-10 px-5 text-sm gap-2",
  };
</script>

<button
  type="button"
  {...rest}
  disabled={disabled || busy}
  aria-busy={busy}
  class="ui-btn inline-flex shrink-0 items-center justify-center press rounded-full border font-semibold whitespace-nowrap transition-[background-color,border-color,color,box-shadow,transform,filter] duration-200 disabled:opacity-45 disabled:saturate-50 {variants[variant]} {sizes[size]} {extra}"
>
  {#if busy}
    <span class="size-3.5 animate-spin rounded-full border-2 border-current border-t-transparent" aria-hidden="true"></span>
  {/if}
  {@render children()}
</button>
