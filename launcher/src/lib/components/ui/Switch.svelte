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
  class="relative inline-flex h-[22px] w-10 shrink-0 items-center rounded-md border border-line-strong bg-white/6 transition-[background-color,border-color] duration-200 disabled:opacity-50 data-[state=checked]:border-accent data-[state=checked]:bg-accent"
>
  <Switch.Thumb
    class="pointer-events-none block size-4 translate-x-[2px] rounded-[4px] bg-white/70 transition-[transform,background-color] duration-200 ease-[var(--ease-out)] data-[state=checked]:translate-x-[19px] data-[state=checked]:bg-white"
  />
</Switch.Root>
