<script lang="ts">
  import { jobs } from "$lib/stores/jobs.svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { bytes } from "$lib/services/format";
  import Progress from "$lib/components/ui/Progress.svelte";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    id: string;
  }
  let { id }: Props = $props();

  const j = $derived(jobs.get(id));
  const determinate = $derived(!!j && j.total > 0 && j.stage !== "build");
  const count = $derived.by(() => {
    if (!j || j.finished) return "";
    if (j.stage === "download") return j.total > 0 ? `${bytes(j.done)} of ${bytes(j.total)}` : bytes(j.done);
    if (j.stage === "check") return `${bytes(j.done)} of ${bytes(j.total)}`;
    if (j.stage === "build") return `${j.done} crates compiled`;
    return "";
  });

  let log = $state<HTMLPreElement | null>(null);
  $effect(() => {
    void j?.lines.length;
    if (log && log.scrollHeight - log.scrollTop - log.clientHeight < 40) log.scrollTop = log.scrollHeight;
  });
</script>

{#if j}
  <div
    class="flex flex-col gap-2.5 rounded-lg border bg-surface p-4 {j.finished && !j.ok ? 'border-bad/40' : j.finished ? 'border-ok/35' : 'border-line'}"
  >
    <div class="flex items-center gap-3">
      <p class="min-w-0 flex-1 truncate font-medium selectable {j.finished && !j.ok ? 'text-bad' : ''}">{j.text}</p>
      <span class="text-xs text-muted tabular">{count}</span>
      {#if j.finished}
        <Button size="sm" variant="ghost" onclick={() => jobs.clear(id)}>Close</Button>
      {:else}
        <Button size="sm" variant="ghost" onclick={() => void app.run(() => api.cancelJob(id))}>Cancel</Button>
      {/if}
    </div>
    <Progress
      value={j.finished ? 1 : determinate ? j.done / j.total : null}
      tone={j.finished ? (j.ok ? "ok" : "bad") : "accent"}
      label={j.text}
    />
    {#if j.lines.length}
      <pre
        bind:this={log}
        class="max-h-48 overflow-auto rounded-md border border-line bg-bg p-2.5 font-mono text-[11px] leading-relaxed text-muted selectable">{j.lines.join("\n")}</pre>
    {/if}
  </div>
{/if}
