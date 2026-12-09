<script lang="ts">
  import { X } from "@lucide/svelte";
  import { toasts } from "$lib/stores/toast.svelte";
</script>

<div class="pointer-events-none fixed right-4 bottom-4 z-[60] flex w-[380px] flex-col gap-2" aria-live="polite">
  {#each toasts.items as t (t.id)}
    <div
      role={t.tone === "bad" ? "alert" : "status"}
      class="stripe pointer-events-auto relative flex items-start gap-3 glass-pop rounded-lg py-3 pr-3.5 pl-4.5 animate-slide-in selectable"
      style="--tone: {t.tone === 'bad' ? 'var(--bad)' : t.tone === 'ok' ? 'var(--ok)' : 'var(--info)'}"
    >
      <p class="min-w-0 flex-1 text-[13px] break-words">{t.text}</p>
      <button type="button" class="text-faint hover:text-fg" aria-label="Dismiss" onclick={() => toasts.dismiss(t.id)}><X class="size-3.5" /></button>
    </div>
  {/each}
</div>
