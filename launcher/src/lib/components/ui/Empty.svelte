<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    body?: string;
    tone?: "neutral" | "bad";
    children?: Snippet;
  }
  let { title, body, tone = "neutral", children }: Props = $props();
</script>

<div class="panel flex flex-col items-start gap-1.5 px-6 py-7">
  <p class="font-display text-[18px] leading-tight font-bold tracking-wide uppercase {tone === 'bad' ? 'text-bad' : 'text-fg'}">{title}</p>
  {#if body}<p class="max-w-xl text-muted">{body}</p>{/if}
  {#if children}<div class="mt-2 flex gap-2">{@render children()}</div>{/if}
</div>
