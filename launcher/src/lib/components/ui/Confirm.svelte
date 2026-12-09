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
    <AlertDialog.Overlay class="overlay fixed inset-0 z-50 animate-fade-in" />
    <AlertDialog.Content
      class="fixed top-1/2 left-1/2 z-50 w-[440px] -translate-x-1/2 -translate-y-1/2 rounded-lg glass-pop p-6 animate-[pop-in_260ms_var(--ease-out)]"
    >
      <AlertDialog.Title class="font-display text-[18px] leading-tight font-bold tracking-wide uppercase">{title}</AlertDialog.Title>
      <AlertDialog.Description class="mt-2 text-muted">{body}</AlertDialog.Description>
      <div class="mt-5 flex justify-end gap-2">
        <AlertDialog.Cancel class="press h-9 rounded-lg border border-white/10 bg-white/6 px-4 text-[13px] font-medium transition-colors hover:bg-white/10">Cancel</AlertDialog.Cancel>
        <AlertDialog.Action
          onclick={() => {
            open = false;
            onConfirm();
          }}
          class="press h-9 rounded-lg border px-4 text-[13px] font-medium {danger ? 'border-bad/60 bg-bad text-white shadow-[0_8px_24px_-8px_var(--bad)] hover:brightness-110' : 'btn-primary'}"
        >
          {action}
        </AlertDialog.Action>
      </div>
    </AlertDialog.Content>
  </AlertDialog.Portal>
</AlertDialog.Root>
