<script lang="ts">
  import { Select } from "bits-ui";
  import { Check, ChevronDown } from "@lucide/svelte";

  export interface Option {
    value: string;
    label: string;
  }

  interface Props {
    value: string;
    options: Option[];
    onChange?: (value: string) => void;
    label?: string;
    disabled?: boolean;
    class?: string;
  }

  let { value = $bindable(), options, onChange, label, disabled = false, class: extra = "w-48" }: Props = $props();

  const current = $derived(options.find((o) => o.value === value)?.label ?? value);
</script>

<Select.Root
  type="single"
  bind:value
  items={options}
  {disabled}
  onValueChange={(v) => onChange?.(v)}
>
  <Select.Trigger
    aria-label={label}
    class="inline-flex h-8 items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-2.5 text-left text-[13px] text-fg hover:border-line-strong disabled:opacity-50 data-[state=open]:border-accent {extra}"
  >
    <span class="truncate">{current}</span>
    <ChevronDown class="size-3.5 shrink-0 text-faint" />
  </Select.Trigger>
  <Select.Portal>
    <Select.Content
      sideOffset={4}
      class="z-50 max-h-72 min-w-(--bits-select-anchor-width) overflow-y-auto rounded-md border border-line-strong bg-surface p-1 shadow-xl shadow-black/40 animate-fade-in"
    >
      <Select.Viewport>
        {#each options as option (option.value)}
          <Select.Item
            value={option.value}
            label={option.label}
            class="flex h-7 cursor-default items-center justify-between gap-3 rounded px-2 text-[13px] text-fg outline-none data-highlighted:bg-surface-3"
          >
            {#snippet children({ selected })}
              <span class="truncate">{option.label}</span>
              {#if selected}<Check class="size-3.5 text-accent-strong" />{/if}
            {/snippet}
          </Select.Item>
        {/each}
      </Select.Viewport>
    </Select.Content>
  </Select.Portal>
</Select.Root>
