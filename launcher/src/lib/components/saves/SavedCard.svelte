<script lang="ts">
  import { FolderOpen, Trash2 } from "@lucide/svelte";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    title: string;
    meta: string;
    tags?: string[];
    primary: string;
    disabled?: boolean;
    onPrimary: () => void;
    onOpen: () => void;
    onRemove: () => void;
  }
  let { title, meta, tags = [], primary, disabled = false, onPrimary, onOpen, onRemove }: Props = $props();
</script>

<article class="panel flex flex-col gap-3 p-4">
  <div>
    <h3 class="font-display text-[18px] leading-tight font-bold tracking-wide uppercase">{title}</h3>
    <p class="mt-0.5 text-xs text-muted">{meta}</p>
  </div>
  {#if tags.length}
    <div class="flex flex-wrap gap-1.5">
      {#each tags.slice(0, 5) as t (t)}<span class="rounded-md bg-surface-3 px-2 py-0.5 text-[11px] text-muted">{t}</span>{/each}
      {#if tags.length > 5}<span class="px-1 py-0.5 text-[11px] text-faint">+{tags.length - 5} more</span>{/if}
    </div>
  {/if}
  <div class="mt-auto flex items-center gap-2">
    <span class="flex-1"></span>
    <Button size="sm" variant="ghost" {disabled} onclick={onOpen}><FolderOpen class="size-3.5" />Open</Button>
    <Button size="sm" variant="ghost" {disabled} onclick={onRemove}><Trash2 class="size-3.5" />Remove</Button>
    <Button size="sm" variant="primary" {disabled} onclick={onPrimary}>{primary}</Button>
  </div>
</article>
