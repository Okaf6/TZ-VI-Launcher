<script lang="ts">
  import { AlertDialog } from "bits-ui";

  interface Props {
    open: boolean;
    title: string;
    body: string;
    action: string;
    danger?: boolean;
    onConfirm: () => void;
  }
  let { open = $bindable(), title, body, action, danger = false, onConfirm }: Props = $props();
</script>

<AlertDialog.Root bind:open>
  <AlertDialog.Portal>
    <AlertDialog.Overlay class="fixed inset-0 z-50 bg-black/60 animate-fade-in" />
    <AlertDialog.Content
      class="fixed top-1/2 left-1/2 z-50 w-[440px] -translate-x-1/2 -translate-y-1/2 rounded-lg border border-line-strong bg-raised p-5 shadow-2xl shadow-black/60 animate-fade-in"
    >
      <AlertDialog.Title class="font-display text-base font-semibold">{title}</AlertDialog.Title>
      <AlertDialog.Description class="mt-2 text-muted">{body}</AlertDialog.Description>
      <div class="mt-5 flex justify-end gap-2">
        <AlertDialog.Cancel class="h-8 rounded-md border border-line bg-surface-2 px-3 text-[13px] font-medium hover:bg-surface-3">Cancel</AlertDialog.Cancel>
        <AlertDialog.Action
          onclick={() => {
            open = false;
            onConfirm();
          }}
          class="h-8 rounded-md px-3 text-[13px] font-medium {danger ? 'bg-bad text-white hover:bg-bad/85' : 'bg-accent text-accent-ink hover:bg-accent-strong'}"
        >
          {action}
        </AlertDialog.Action>
      </div>
    </AlertDialog.Content>
  </AlertDialog.Portal>
</AlertDialog.Root>
