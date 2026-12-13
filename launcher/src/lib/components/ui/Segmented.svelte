<script lang="ts" generics="T extends string">
  interface Props {
    value: T;
    options: { value: T; label: string }[];
    label: string;
    onChange: (value: T) => void;
    disabled?: boolean;
  }
  let { value, options, label, onChange, disabled = false }: Props = $props();

  const index = $derived(options.findIndex((o) => o.value === value));
</script>

<!-- Equal columns, so the lit pill slides by its own width from option to option. -->
<div
  role="radiogroup"
  aria-label={label}
  class="ui-seg relative inline-grid h-8 auto-cols-fr grid-flow-col items-center rounded-full border border-line bg-white/5 p-0.5"
>
  {#if index >= 0}
    <span
      aria-hidden="true"
      class="absolute top-0.5 bottom-0.5 left-0.5 rounded-full bg-white/10 shadow-[inset_0_0_0_1px_rgb(255_255_255/0.08)] transition-transform duration-300 ease-[var(--ease-out)]"
      style:width="calc((100% - 4px) / {options.length})"
      style:transform="translateX({index * 100}%)"
    ></span>
  {/if}
  {#each options as option (option.value)}
    <button
      type="button"
      role="radio"
      aria-checked={value === option.value}
      {disabled}
      onclick={() => onChange(option.value)}
      class="relative h-full rounded px-3 text-[11px] font-bold tracking-[0.08em] uppercase whitespace-nowrap transition-colors duration-200 disabled:opacity-50 {value === option.value ? 'text-fg' : 'text-muted hover:text-fg'}"
    >
      {option.label}
    </button>
  {/each}
</div>
