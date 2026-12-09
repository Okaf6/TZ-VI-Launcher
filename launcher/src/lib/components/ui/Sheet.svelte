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
    <Dialog.Overlay class="overlay fixed top-10 right-0 bottom-0 left-0 z-40 animate-fade-in" />
    <Dialog.Content
      class="fixed top-12 right-3 bottom-3 z-50 flex max-w-[calc(100vw-5.5rem)] flex-col rounded-2xl glass-pop shadow-[0_24px_60px_-20px_rgb(0_0_0/0.7)] outline-none animate-slide-in {width}"
    >
      <div class="flex items-start gap-3 px-5 pt-4 pb-2">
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
      <div class="min-h-0 flex-1 overflow-y-auto px-5 pt-2 pb-5">
        {@render children()}
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
