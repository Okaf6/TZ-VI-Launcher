<script lang="ts">
  // Markdown drawn as the page's own elements (services/readme.ts); nothing is put in as HTML.
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { linkify, parseMarkdown, type Inline } from "$lib/services/readme";

  interface Props {
    text: string;
  }
  let { text }: Props = $props();

  const blocks = $derived(parseMarkdown(text));
</script>

{#snippet spans(parts: Inline[])}
  {#each parts as p, i (i)}
    {#if p.t === "text"}{p.v}{:else if p.t === "bold"}<strong class="font-semibold text-fg">{p.v}</strong>{:else if p.t === "code"}<code class="rounded bg-white/8 px-1 py-px font-mono text-[0.88em] text-fg">{p.v}</code>{:else}<button
        type="button"
        class="text-accent-strong underline decoration-accent/40 underline-offset-2 hover:decoration-accent"
        title={p.href}
        onclick={() => void app.run(() => api.openUrl(p.href))}>{p.v}</button
      >{/if}
  {/each}
{/snippet}

<div class="selectable text-[13px] leading-relaxed text-fg/90">
  {#each blocks as b, i (i)}
    {#if b.t === "h"}
      {#if b.level === 1}
        <h3 class="mt-5 mb-2 font-display text-[18px] font-bold tracking-wide uppercase first:mt-0">{@render spans(b.v)}</h3>
      {:else}
        <h4 class="mt-4 mb-1.5 text-[13.5px] font-semibold text-fg first:mt-0">{@render spans(b.v)}</h4>
      {/if}
    {:else if b.t === "p"}
      <p class="my-2">{@render spans(b.v)}</p>
    {:else if b.t === "list"}
      {#if b.ordered}
        <ol class="my-2 list-decimal space-y-1 pl-5 marker:text-faint">{#each b.items as it, j (j)}<li>{@render spans(it)}</li>{/each}</ol>
      {:else}
        <ul class="my-2 list-disc space-y-1 pl-5 marker:text-accent">{#each b.items as it, j (j)}<li>{@render spans(it)}</li>{/each}</ul>
      {/if}
    {:else if b.t === "quote"}
      <blockquote class="my-2 border-l-2 border-accent/50 pl-3 text-muted">{@render spans(b.v)}</blockquote>
    {:else if b.t === "rule"}
      <hr class="my-4 border-line" />
    {:else if b.plain}
      <pre class="my-2 font-mono text-[12px] whitespace-pre-wrap">{@render spans(linkify(b.v))}</pre>
    {:else}
      <pre class="my-2 overflow-x-auto rounded-md border border-line bg-black/30 px-3 py-2 font-mono text-[11.5px]">{b.v}</pre>
    {/if}
  {/each}
</div>
