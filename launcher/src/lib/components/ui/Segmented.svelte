<script lang="ts" generics="T extends string">
  interface Props {
    value: T;
    options: { value: T; label: string }[];
    label: string;
    onChange: (value: T) => void;
    disabled?: boolean;
  }
  let { value, options, label, onChange, disabled = false }: Props = $props();
</script>

<div role="radiogroup" aria-label={label} class="inline-flex h-8 items-center rounded-md border border-line bg-surface-2 p-0.5">
  {#each options as option (option.value)}
    <button
      type="button"
      role="radio"
      aria-checked={value === option.value}
      {disabled}
      onclick={() => onChange(option.value)}
      class="h-full rounded px-2.5 text-xs font-medium transition-colors disabled:opacity-50 {value === option.value
        ? 'bg-surface-3 text-fg shadow-sm'
        : 'text-muted hover:text-fg'}"
    >
      {option.label}
    </button>
  {/each}
</div>
