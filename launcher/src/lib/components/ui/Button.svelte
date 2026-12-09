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
    primary: "bg-accent text-accent-ink hover:bg-accent-strong border-transparent",
    secondary: "bg-surface-2 text-fg border-line hover:bg-surface-3 hover:border-line-strong",
    ghost: "bg-transparent text-muted border-transparent hover:bg-surface-2 hover:text-fg",
    danger: "bg-transparent text-bad border-line hover:bg-bad/10 hover:border-bad/40",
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
  class="inline-flex shrink-0 items-center justify-center rounded-md border font-medium whitespace-nowrap transition-colors duration-100 disabled:opacity-50 {variants[variant]} {sizes[size]} {extra}"
>
  {#if busy}
    <span class="size-3.5 animate-spin rounded-full border-2 border-current border-t-transparent" aria-hidden="true"></span>
  {/if}
  {@render children()}
</button>
