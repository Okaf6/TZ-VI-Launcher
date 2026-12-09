<script lang="ts">
  import { FileText, FolderOpen } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { linkify, parseMarkdown, parsePlain, type Inline } from "$lib/services/readme";
  import type { Readme } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    readme: Readme;
    id: string;
  }
  let { readme, id }: Props = $props();

  const blocks = $derived(readme.markdown ? parseMarkdown(readme.text) : parsePlain(readme.text));

  function open(href: string) {
    void app.run(() => api.openUrl(href));
  }
</script>

{#snippet spans(parts: Inline[])}
  {#each parts as p, i (i)}
    {#if p.t === "text"}{p.v}{:else if p.t === "bold"}<strong class="font-semibold text-fg">{p.v}</strong>{:else if p.t === "code"}<code class="rounded bg-surface-3 px-1 py-px font-mono text-[0.88em] text-fg">{p.v}</code>{:else}<button
        type="button"
        class="text-accent-strong underline decoration-accent/40 underline-offset-2 hover:decoration-accent"
        title={p.href}
        onclick={() => open(p.href)}>{p.v}</button
      >{/if}
  {/each}
{/snippet}

<div class="panel overflow-hidden p-0!">
  <div class="flex items-center gap-2 border-b border-line px-5 py-3">
    <FileText class="size-4 text-muted" />
    <span class="flex-1 font-mono text-xs text-muted">{readme.name}</span>
    <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openBuild(id, "app"))}><FolderOpen class="size-3.5" />Open folder</Button>
  </div>
  <article class="selectable max-w-[860px] px-7 py-6 text-[13.5px] leading-relaxed text-fg/90">
    {#each blocks as b, i (i)}
      {#if b.t === "h"}
        {#if b.level === 1}
          <h2 class="mt-7 mb-3 font-display text-xl font-semibold text-fg first:mt-0">{@render spans(b.v)}</h2>
        {:else if b.level === 2}
          <h3 class="mt-6 mb-2 font-display text-base font-semibold text-fg first:mt-0">{@render spans(b.v)}</h3>
        {:else}
          <h4 class="mt-5 mb-2 text-sm font-semibold text-fg first:mt-0">{@render spans(b.v)}</h4>
        {/if}
      {:else if b.t === "p"}
        <p class="my-3">{@render spans(b.v)}</p>
      {:else if b.t === "list"}
        {#if b.ordered}
          <ol class="my-3 list-decimal space-y-1 pl-6 marker:text-faint">{#each b.items as it, j (j)}<li>{@render spans(it)}</li>{/each}</ol>
        {:else}
          <ul class="my-3 list-disc space-y-1 pl-6 marker:text-faint">{#each b.items as it, j (j)}<li>{@render spans(it)}</li>{/each}</ul>
        {/if}
      {:else if b.t === "quote"}
        <blockquote class="my-3 border-l-2 border-accent/50 pl-4 text-muted">{@render spans(b.v)}</blockquote>
      {:else if b.t === "rule"}
        <hr class="my-6 border-line" />
      {:else if b.plain}
        <pre class="my-3 font-mono text-[12.5px] leading-relaxed whitespace-pre-wrap text-fg/85">{@render spans(linkify(b.v))}</pre>
      {:else}
        <pre class="my-3 overflow-x-auto rounded-lg border border-line bg-bg px-4 py-3 font-mono text-[12px] leading-relaxed">{b.v}</pre>
      {/if}
    {/each}
  </article>
</div>
