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
  class="ui-switch relative inline-flex h-[26px] w-[46px] shrink-0 items-center rounded-full bg-white/12 p-[3px] transition-colors duration-200 disabled:cursor-default disabled:opacity-50 data-[state=checked]:bg-accent"
>
  <Switch.Thumb
    class="pointer-events-none block size-5 rounded-full bg-white shadow-[0_1px_2px_rgb(0_0_0/0.45),0_2px_6px_rgb(0_0_0/0.35)] transition-transform duration-200 ease-[var(--ease-out)] data-[state=checked]:translate-x-5"
  />
</Switch.Root>
