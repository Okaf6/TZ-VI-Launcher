<script lang="ts">
  // "What's new": shown once after the launcher or a build was updated, and from About or a
  // build's menu by hand. Notes come from the release on GitHub.
  import { Dialog } from "bits-ui";
  import { Sparkles, ExternalLink, X } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { dateOf } from "$lib/services/format";
  import Markdown from "$lib/components/ui/Markdown.svelte";
  import Button from "$lib/components/ui/Button.svelte";
  import Badge from "$lib/components/ui/Badge.svelte";

  const notes = $derived(app.notesManual ?? app.notes);
  const manual = $derived(app.notesManual !== null);
  let open = $state(false);
  let at = $state(0);

  $effect(() => {
    open = notes.length > 0;
    at = 0;
  });

  const note = $derived(notes[Math.min(at, notes.length - 1)] ?? null);
</script>

<Dialog.Root
  bind:open
  onOpenChange={(o) => {
    if (!o) void app.notesDone();
  }}
>
  <Dialog.Portal>
    <Dialog.Overlay class="overlay fixed inset-0 z-50 animate-fade-in" />
    <Dialog.Content
      class="fixed top-1/2 left-1/2 z-50 flex max-h-[80vh] w-[760px] max-w-[calc(100vw-4rem)] -translate-x-1/2 -translate-y-1/2 flex-col overflow-hidden rounded-xl glass-pop outline-none animate-[pop-in_260ms_var(--ease-out)]"
    >
      {#if note}
        <div class="relative shrink-0 overflow-hidden border-b border-line px-6 pt-5 pb-4">
          <div class="pointer-events-none absolute -top-20 -right-10 size-56 rounded-full bg-accent/20 blur-3xl"></div>
          <p class="eyebrow flex items-center gap-1.5"><Sparkles class="size-3.5 text-accent-strong" />{manual ? "Release notes" : "What's new"}</p>
          <Dialog.Title class="mt-1 font-display text-[28px] leading-none font-bold tracking-wide uppercase">
            {note.title} <span class="break-all text-accent-strong">{note.tag}</span>
          </Dialog.Title>
          <Dialog.Description class="mt-1.5 flex flex-wrap items-center gap-2 text-xs text-muted">
            {#if note.name !== note.tag}<span class="font-semibold text-fg">{note.name}</span>{/if}
            {#if note.published}<span>{dateOf(note.published)}</span>{/if}
            {#if note.installed}<Badge tone="ok">Installed</Badge>{/if}
          </Dialog.Description>
          <Dialog.Close class="press absolute top-4 right-4 grid size-8 place-items-center rounded-lg text-muted hover:bg-white/8 hover:text-fg" aria-label="Close"><X class="size-4" /></Dialog.Close>
        </div>
        <div class="flex min-h-0 flex-1">
          {#if notes.length > 1}
            <nav class="w-48 shrink-0 overflow-y-auto border-r border-line p-2" aria-label="Releases">
              {#each notes as n, k (n.key)}
                <button
                  type="button"
                  class="flex w-full flex-col rounded-md px-2.5 py-2 text-left transition-colors {k === at ? 'bg-accent/14 text-fg' : 'text-muted hover:bg-white/4 hover:text-fg'}"
                  onclick={() => (at = k)}
                >
                  <span class="truncate text-[12px] font-semibold">{manual ? n.tag : n.title}</span>
                  <span class="truncate text-[11px] text-faint">{manual ? dateOf(n.published) : n.tag}</span>
                </button>
              {/each}
            </nav>
          {/if}
          <div class="min-h-0 flex-1 overflow-y-auto px-6 py-4">
            {#if note.body.trim()}
              <Markdown text={note.body} />
            {:else}
              <p class="text-[13px] text-muted">This release has no notes.</p>
            {/if}
          </div>
        </div>
        <div class="flex shrink-0 items-center gap-2 border-t border-line bg-black/20 px-6 py-3">
          {#if note.url}
            <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.openUrl(note.url))}>On GitHub<ExternalLink class="size-3" /></Button>
          {/if}
          <span class="flex-1"></span>
          <Button size="sm" variant="primary" onclick={() => {
              open = false;
              void app.notesDone();
            }}>{manual ? "Close" : "Got it"}</Button>
        </div>
      {/if}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
