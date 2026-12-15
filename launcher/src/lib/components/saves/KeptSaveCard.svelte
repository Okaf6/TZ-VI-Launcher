<script lang="ts">
  // A save the player kept: their own picture, or a chapter card drawn from where the save is
  // in the story. Rename, export as a zip, set a picture, open, remove, use.
  import { DropdownMenu } from "bits-ui";
  import { FolderOpen, Trash2, Pencil, FileArchive, ImagePlus, ImageOff, MoreHorizontal, Save, Check, X, Copy } from "@lucide/svelte";
  import { place } from "$lib/services/story";
  import type { SaveInfo } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    save: SaveInfo;
    meta: string;
    /** The newest autosave's mission, if the save has one. */
    latest: string | null;
    tags: string[];
    disabled?: boolean;
    index?: number;
    onUse: () => void;
    onOpen: () => void;
    onRemove: () => void;
    onRename: (name: string) => Promise<boolean>;
    onExport: () => void;
    onPicture: (clear: boolean) => void;
    /** Other installed builds this save can be copied onto. Hidden when the list is empty. */
    copyTo?: { id: string; name: string }[];
    onCopy?: (id: string) => void;
  }
  let { save, meta, latest, tags, disabled = false, index = 0, onUse, onOpen, onRemove, onRename, onExport, onPicture, copyTo = [], onCopy }: Props = $props();

  const at = $derived(latest ? place(latest) : null);
  let renaming = $state(false);
  let name = $state("");

  async function rename() {
    if (!name.trim()) return;
    if (await onRename(name)) renaming = false;
  }

  const item = "flex h-8 cursor-default items-center gap-2.5 rounded-md px-2.5 text-[13px] outline-none transition-colors data-highlighted:bg-accent/18 data-disabled:opacity-40";
</script>

<article class="group panel lift rise flex flex-col overflow-hidden p-0! hover:border-line-strong" style="--i: {index}" data-jump="save-{save.id}">
  <div class="relative h-32 overflow-hidden">
    {#if save.picture}
      <img src={save.picture} alt="" class="absolute inset-0 size-full object-cover transition-transform duration-700 ease-[var(--ease-out)] group-hover:scale-105" />
      <div class="absolute inset-0 bg-linear-to-t from-card via-card/30 to-transparent"></div>
    {:else}
      <!-- The chapter card: drawn here, no game art. -->
      <div class="chapter absolute inset-0" style="--hue: {at ? (at.chapter * 57) % 360 : 260}">
        <span class="absolute -right-2 -bottom-8 font-display text-[132px] leading-none font-bold text-white/7 select-none">{at ? at.chapter : "?"}</span>
        <div class="absolute top-3 left-4">
          <p class="text-[10px] font-bold tracking-[0.18em] text-white/55 uppercase">{at ? `Chapter ${at.chapter}` : "Free roam"}</p>
          <p class="mt-1 max-w-[230px] font-display text-[20px] leading-[1.05] font-bold tracking-wide text-white uppercase">{at?.name ?? latest ?? "Your save"}</p>
        </div>
        {#if at}
          <div class="absolute inset-x-4 bottom-3">
            <div class="flex items-center justify-between text-[10px] font-bold tracking-[0.1em] text-white/60 uppercase">
              <span>Mission {at.index} of {at.total}</span>{#if at.pct != null}<span>{at.pct}%</span>{/if}
            </div>
            {#if at.pct != null}<div class="mt-1 h-1 overflow-hidden rounded-full bg-white/12"><div class="h-full rounded-full bg-white/80" style:width="{at.pct}%"></div></div>{/if}
          </div>
        {/if}
      </div>
    {/if}

    <DropdownMenu.Root>
      <DropdownMenu.Trigger class="press absolute top-2.5 right-2.5 grid size-7 place-items-center rounded-md border border-white/12 bg-black/45 text-white/80 opacity-0 backdrop-blur-md transition-opacity group-hover:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100" aria-label="More for {save.name}">
        <MoreHorizontal class="size-3.5" />
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content align="end" sideOffset={6} class="z-50 w-56 rounded-lg glass-pop p-1 animate-pop-in">
          <DropdownMenu.Item class={item} onSelect={() => ((name = save.name), (renaming = true))}><Pencil class="size-4 text-muted" />Rename</DropdownMenu.Item>
          <DropdownMenu.Item class={item} onSelect={onExport}><FileArchive class="size-4 text-muted" />Export as a zip…</DropdownMenu.Item>
          <DropdownMenu.Item class={item} onSelect={() => onPicture(false)}><ImagePlus class="size-4 text-muted" />{save.picture ? "Change the picture…" : "Add a picture…"}</DropdownMenu.Item>
          {#if save.picture}
            <DropdownMenu.Item class={item} onSelect={() => onPicture(true)}><ImageOff class="size-4 text-muted" />Remove the picture</DropdownMenu.Item>
          {/if}
          <DropdownMenu.Item class={item} onSelect={onOpen}><FolderOpen class="size-4 text-muted" />Open its folder</DropdownMenu.Item>
          {#if copyTo.length && onCopy}
            <DropdownMenu.Separator class="my-1 h-px bg-line" />
            <DropdownMenu.Item class="{item} pointer-events-none text-faint" disabled><Copy class="size-4" />Copy onto</DropdownMenu.Item>
            {#each copyTo as b (b.id)}
              <DropdownMenu.Item class="{item} pl-9" disabled={disabled} onSelect={() => onCopy(b.id)}>{b.name}</DropdownMenu.Item>
            {/each}
          {/if}
          <DropdownMenu.Separator class="my-1 h-px bg-line" />
          <DropdownMenu.Item class="{item} text-bad" onSelect={onRemove}><Trash2 class="size-4" />Remove…</DropdownMenu.Item>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  </div>

  <div class="flex flex-1 flex-col gap-3 px-4 pt-3 pb-4">
    {#if renaming}
      <form
        class="flex items-center gap-1.5"
        onsubmit={(e) => {
          e.preventDefault();
          void rename();
        }}
      >
        <label class="field h-8 flex-1">
          <!-- svelte-ignore a11y_autofocus -->
          <input class="min-w-0 flex-1 bg-transparent text-[13px] outline-none" maxlength="40" bind:value={name} autofocus aria-label="New name" />
        </label>
        <Button size="sm" variant="primary" type="submit" disabled={!name.trim()} aria-label="Save the name"><Check class="size-3.5" /></Button>
        <Button size="sm" variant="ghost" type="button" aria-label="Cancel" onclick={() => (renaming = false)}><X class="size-3.5" /></Button>
      </form>
    {:else}
      <div>
        <h3 class="truncate font-display text-[18px] leading-tight font-bold tracking-wide uppercase" title={save.name}>{save.name}</h3>
        <p class="mt-0.5 text-xs text-muted">{meta}</p>
      </div>
    {/if}
    {#if tags.length}
      <div class="flex flex-wrap gap-1.5">
        {#each tags.slice(0, 4) as t (t)}<span class="rounded-md bg-surface-3 px-2 py-0.5 text-[11px] text-muted">{t}</span>{/each}
        {#if tags.length > 4}<span class="px-1 py-0.5 text-[11px] text-faint" title={tags.slice(4).join(", ")}>+{tags.length - 4} more</span>{/if}
      </div>
    {/if}
    <div class="mt-auto flex items-center gap-2 pt-1">
      <span class="flex-1"></span>
      <Button size="sm" variant="primary" {disabled} onclick={onUse}><Save class="size-3.5" />Use</Button>
    </div>
  </div>
</article>

<style>
  .chapter {
    background:
      radial-gradient(120% 90% at 0% 0%, hsl(var(--hue) 70% 42% / 0.85), transparent 60%),
      radial-gradient(100% 120% at 100% 100%, hsl(calc(var(--hue) + 40) 75% 30% / 0.9), transparent 55%),
      linear-gradient(135deg, hsl(var(--hue) 40% 14%), hsl(calc(var(--hue) + 30) 45% 9%));
  }
</style>
