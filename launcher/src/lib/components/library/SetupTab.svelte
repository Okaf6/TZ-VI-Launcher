<script lang="ts">
  // What this PC looks like for the build that is open. Every row is a real check.
  // Apply only does the change named on that row.
  import { RefreshCw } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { toasts } from "$lib/stores/toast.svelte";
  import type { Install, SetupReport } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  let report = $state<SetupReport | null>(null);
  let busy = $state("");
  const recommended = $derived((report?.rows ?? []).filter((r) => r.action && (r.level === "warn" || r.level === "bad")));

  async function load() {
    report = await api.setupStatus(inst.id).catch(() => null);
  }

  $effect(() => {
    void inst.id;
    void changes.builds;
    void load();
  });

  async function apply(action: string): Promise<boolean> {
    if (action === "saves") {
      app.open("saves");
      return true;
    }
    busy = action;
    const ok = await app.run(() => api.setupApply(inst.id, action));
    busy = "";
    if (ok) {
      if (action === "hags") toasts.show("Windows asks for administrator. Hardware GPU scheduling turns on after a restart.", "ok");
      else if (action === "pagefile") toasts.show("Windows asks for administrator. The page file becomes system managed; a restart may be needed.", "ok");
      else if (action === "nv") toasts.show("Windows asks for administrator, then this build raises the shader heap.", "ok");
      else if (action === "series-s") toasts.show("This build will start as Series S.", "ok");
      else if (action === "gpu") toasts.show("Windows will give this program the high performance GPU.", "ok");
      await load();
    }
    return !!ok;
  }

  async function applyAll() {
    const rows = recommended;
    for (const row of rows) {
      if (!(await apply(row.action))) return;
    }
  }
</script>

<section class="panel p-5">
  <div class="flex flex-wrap items-center gap-3">
    <div class="min-w-0 flex-1">
      <p class="eyebrow">PC setup</p>
      <h2 class="font-display text-[22px] leading-none font-bold tracking-wide uppercase">
        {#if report}{report.todo ? `${report.todo} to look at` : "Looks ready"}{:else}Checking this PC{/if}
      </h2>
      <p class="mt-1 text-xs text-muted">Read from this PC for {inst.name}. Nothing changes until you press a button. Some of those ask for administrator.</p>
    </div>
    <Button variant="ghost" size="sm" onclick={() => void load()}><RefreshCw class="size-3.5" />Recheck</Button>
    {#if recommended.length}
      <Button variant="primary" size="sm" busy={!!busy} onclick={() => void applyAll()}>Apply recommended ({recommended.length})</Button>
    {/if}
  </div>
</section>

{#if report}
  <div class="mt-3 flex flex-col gap-2">
    {#each report.rows as row (row.id)}
      <section class="panel flex flex-wrap items-center gap-4 px-5 py-4">
        <span class="size-2 shrink-0 rounded-full {row.level === 'ok' ? 'bg-ok' : row.level === 'bad' ? 'bg-bad' : row.level === 'warn' ? 'bg-warn' : 'bg-white/30'}"></span>
        <div class="min-w-0 flex-1">
          <p class="font-display text-[16px] leading-tight font-bold tracking-wide uppercase">{row.title}</p>
          <p class="mt-1 text-xs text-muted">{row.detail}</p>
        </div>
        {#if row.action}
          <Button size="sm" variant={row.level === "warn" || row.level === "bad" ? "primary" : "ghost"} busy={busy === row.action} onclick={() => void apply(row.action)}>
            {row.action_label}
          </Button>
        {/if}
      </section>
    {/each}
  </div>
{/if}
