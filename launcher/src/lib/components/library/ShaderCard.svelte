<script lang="ts">
  // Shaders before the first start. Darner-family builds prepare every known pipeline and exit
  // (`<exe> preload <game> --all`); larp builds build them while playing and keep them, so for
  // those this shows what is kept and can clear it.
  import { Zap, Square, CircleCheck, Eraser, Layers3 } from "@lucide/svelte";
  import { onMount } from "svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import { bytes, dateTimeOfEpoch, grouped } from "$lib/services/format";
  import type { Install, ShaderStatus } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";
  import Progress from "$lib/components/ui/Progress.svelte";
  import Confirm from "$lib/components/ui/Confirm.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  let status = $state<ShaderStatus | null>(null);
  let clearOpen = $state(false);
  const job = $derived(`shaders-${inst.id}`);
  const progress = $derived(jobs.get(job));
  const working = $derived(jobs.running(job));
  const running = $derived(app.running === inst.id);

  async function load() {
    status = await api.shaderStatus(inst.id).catch(() => null);
  }

  $effect(() => {
    void inst.id;
    void changes.shaders;
    void load();
  });

  onMount(() =>
    jobs.onFinish((e) => {
      if (e.id === job) void load();
    }),
  );

  async function prepare() {
    const id = await app.run(() => api.shaderPrepare(inst.id));
    if (id) jobs.begin(id, "Starting");
  }

  async function clear() {
    const s = await app.run(() => api.shaderClear(inst.id));
    if (s) {
      status = s;
      toasts.show("Cleared. The next start builds the pipelines again.", "ok");
    }
  }

  const share = $derived(progress && progress.total > 0 ? Math.min(1, progress.done / progress.total) : null);
</script>

{#if status && status.kind !== "none"}
  <section class="panel stripe relative overflow-hidden p-5 pl-6">
    <div class="flex flex-wrap items-center gap-4">
      <span class="icon-well size-10 {status.prepared && !working ? '!text-ok' : ''}">
        {#if status.prepared && !working}<CircleCheck class="size-5" />{:else if status.kind === "larp"}<Layers3 class="size-5" />{:else}<Zap class="size-5" />{/if}
      </span>
      <div class="min-w-0 flex-1">
        <p class="eyebrow">Shaders</p>
        {#if status.kind === "preload" || status.kind === "prepare"}
          {#if working}
            <p class="font-display text-[19px] leading-tight font-bold tracking-wide uppercase">Preparing…</p>
            <p class="text-xs text-muted">{progress?.text || "Starting"}{#if progress && progress.total > 0} · {grouped(progress.done)} of {grouped(progress.total)}{/if}</p>
          {:else if status.prepared}
            <p class="font-display text-[19px] leading-tight font-bold tracking-wide uppercase">Ready</p>
            <p class="text-xs text-muted">Every known pipeline was prepared {dateTimeOfEpoch(status.prepared_at)}. Starts and new areas won't stutter for them.</p>
          {:else}
            <p class="font-display text-[19px] leading-tight font-bold tracking-wide uppercase">Not prepared yet</p>
            <p class="text-xs text-muted">Prepare them now, before playing, so the first minutes don't stutter. It takes a while once (often 30–60 minutes); later starts are fast.</p>
          {/if}
        {:else}
          <p class="font-display text-[19px] leading-tight font-bold tracking-wide uppercase">{status.pipelines ? `${grouped(status.pipelines)} pipelines kept` : "Built while you play"}</p>
          <p class="text-xs text-muted">
            {status.pipelines
              ? `This build keeps what it built (${bytes(status.bytes)}), so places you have been don't stutter again.`
              : "This build can't prepare ahead: it builds pipelines the first time it needs them and keeps them. The first minutes stutter, then it settles."}
          </p>
        {/if}
      </div>
      {#if status.kind === "preload" || status.kind === "prepare"}
        {#if working}
          <Button size="sm" variant="danger" onclick={() => void app.run(() => api.cancelJob(job))}><Square class="size-3.5" />Stop</Button>
        {:else}
          <Button size="sm" variant={status.prepared ? "ghost" : "primary"} disabled={!!app.running} title={app.running ? "Close the game first" : undefined} onclick={() => void prepare()}>
            <Zap class="size-3.5" />{status.prepared ? "Prepare again" : "Prepare shaders"}
          </Button>
        {/if}
      {:else if status.pipelines}
        <Button size="sm" variant="ghost" disabled={running} onclick={() => (clearOpen = true)}><Eraser class="size-3.5" />Clear cache…</Button>
      {/if}
    </div>
    {#if working}
      <div class="mt-4">
        <Progress value={share} label="Preparing shaders" />
        {#if progress?.lines.length}
          <p class="mt-2 truncate font-mono text-[11px] text-faint">{progress.lines[progress.lines.length - 1]}</p>
        {/if}
        <p class="mt-1 text-[11px] text-faint">Stopping keeps what is done; the next Prepare goes on from there.</p>
      </div>
    {/if}
  </section>
{/if}

<Confirm
  bind:open={clearOpen}
  title="Clear {inst.name}'s pipelines?"
  body="Deletes the pipelines kept in app\cache\pipelines. They can't be brought back; the next start builds them again and stutters until it has. Do this after a driver update or when the crash helper says so."
  action="Clear"
  danger
  onConfirm={() => void clear()}
/>
