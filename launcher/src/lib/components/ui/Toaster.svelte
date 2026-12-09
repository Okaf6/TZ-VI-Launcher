<script lang="ts">
  import { X } from "@lucide/svelte";
  import { toasts } from "$lib/stores/toast.svelte";
</script>

<div class="pointer-events-none fixed right-4 bottom-4 z-[60] flex w-[380px] flex-col gap-2" aria-live="polite">
  {#each toasts.items as t (t.id)}
    <div
      role={t.tone === "bad" ? "alert" : "status"}
      class="pointer-events-auto flex items-start gap-3 rounded-lg border bg-surface px-3.5 py-2.5 shadow-xl shadow-black/40 animate-slide-in selectable {t.tone === 'bad'
        ? 'border-bad/40'
        : t.tone === 'ok'
          ? 'border-ok/35'
          : 'border-line-strong'}"
    >
      <span class="mt-1.5 size-1.5 shrink-0 rounded-full {t.tone === 'bad' ? 'bg-bad' : t.tone === 'ok' ? 'bg-ok' : 'bg-info'}"></span>
      <p class="min-w-0 flex-1 text-[13px] break-words">{t.text}</p>
      <button type="button" class="text-faint hover:text-fg" aria-label="Dismiss" onclick={() => toasts.dismiss(t.id)}><X class="size-3.5" /></button>
    </div>
  {/each}
</div>
