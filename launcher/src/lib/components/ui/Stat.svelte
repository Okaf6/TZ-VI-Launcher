<script lang="ts">
  interface Props {
    value: string;
    label: string;
    unit?: string;
    hint?: string;
  }
  let { value, label, unit, hint }: Props = $props();
</script>

<div class="flex min-w-0 flex-col gap-0.5" title={hint}>
  <span class="font-display text-xl leading-tight font-semibold tracking-tight tabular">
    {value}{#if unit && value !== "—"}<span class="ml-0.5 text-xs font-medium text-muted">{unit}</span>{/if}
  </span>
  <span class="truncate text-xs text-muted">{label}</span>
</div>
