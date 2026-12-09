<script lang="ts">
  import { Dialog } from "bits-ui";
  import { X } from "@lucide/svelte";
  import type { Snippet } from "svelte";

  interface Props {
    open: boolean;
    title: string;
    description?: string;
    width?: string;
    onClose?: () => void;
    header?: Snippet;
    children: Snippet;
  }
  let { open = $bindable(), title, description, width = "w-[760px]", onClose, header, children }: Props = $props();
</script>

<Dialog.Root
  bind:open
  onOpenChange={(o) => {
    if (!o) onClose?.();
  }}
>
  <Dialog.Portal>
    <Dialog.Overlay class="overlay fixed inset-0 z-40 animate-fade-in" />
    <Dialog.Content
      class="fixed inset-y-0 right-0 z-50 flex max-w-[calc(100vw-80px)] flex-col glass-pop rounded-l-2xl border-y-0! border-r-0! outline-none animate-slide-in {width}"
    >
      <div class="flex items-start gap-3 border-b border-white/8 px-6 py-5">
        <div class="min-w-0 flex-1">
          {#if header}
            {@render header()}
          {:else}
            <Dialog.Title class="font-display text-[21px] leading-tight font-bold tracking-wide uppercase">{title}</Dialog.Title>
          {/if}
          {#if description}
            <Dialog.Description class="mt-0.5 text-muted">{description}</Dialog.Description>
          {/if}
        </div>
        <Dialog.Close class="press grid size-8 place-items-center rounded-lg text-muted transition-[background-color,color,transform] duration-200 hover:rotate-90 hover:bg-white/8 hover:text-fg" aria-label="Close">
          <X class="size-4" />
        </Dialog.Close>
      </div>
      <div class="min-h-0 flex-1 overflow-y-auto px-6 py-5">
        {@render children()}
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
