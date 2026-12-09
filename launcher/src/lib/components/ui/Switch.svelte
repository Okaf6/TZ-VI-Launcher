<script lang="ts">
  import { Switch } from "bits-ui";

  interface Props {
    checked: boolean;
    onChange?: (checked: boolean) => void;
    label: string;
    disabled?: boolean;
  }
  let { checked = $bindable(), onChange, label, disabled = false }: Props = $props();
</script>

<Switch.Root
  bind:checked
  {disabled}
  aria-label={label}
  onCheckedChange={(v) => onChange?.(v)}
  class="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full border border-line-strong bg-surface-3 transition-colors disabled:opacity-50 data-[state=checked]:border-transparent data-[state=checked]:bg-accent"
>
  <Switch.Thumb
    class="pointer-events-none block size-3.5 translate-x-0.5 rounded-full bg-fg shadow transition-transform data-[state=checked]:translate-x-[18px] data-[state=checked]:bg-accent-ink"
  />
</Switch.Root>
