<script lang="ts">
  // Pipelines, shaders and saves a PortWatch build already kept when it was started on its own.
  import { FolderInput } from "@lucide/svelte";
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import { changes } from "$lib/stores/changes.svelte";
  import { jobs } from "$lib/stores/jobs.svelte";
  import { bytes } from "$lib/services/format";
  import type { BroughtPiece, Install } from "$lib/types";
  import Button from "$lib/components/ui/Button.svelte";

  interface Props {
    inst: Install;
  }
  let { inst }: Props = $props();

  let pieces = $state<BroughtPiece[]>([]);
  const job = $derived(`bring-${inst.id}`);
  const working = $derived(jobs.running(job));
  const progress = $derived(jobs.get(job));

  const label: Record<BroughtPiece["kind"], string> = {
    cache: "Pipelines and shaders",
    saves: "Saves",
    settings: "Picture settings",
  };

  async function load() {
    const found = await api.broughtList(inst.id).catch(() => null);
    pieces = found?.pieces ?? [];
  }

  async function bring(piece: BroughtPiece) {
    const id = await app.run(() => api.broughtCopy(inst.id, piece.kind, piece.from));
    if (id) jobs.begin(id, "Copying");
  }

  $effect(() => {
    void inst.id;
    void changes.shaders;
    void changes.saves;
    void load();
  });
</script>

{#if pieces.length}
  <section class="panel flex flex-col gap-3 p-5">
    <div>
      <p class="eyebrow">Already on this PC</p>
      <p class="text-xs text-muted">This PortWatch build kept these when it was started on its own. Bringing them in copies them. The originals stay.</p>
    </div>
    {#each pieces as piece (`${piece.kind}:${piece.from}`)}
      <div class="flex flex-wrap items-center gap-3">
        <span class="icon-well size-9"><FolderInput class="size-4" /></span>
        <div class="min-w-0 flex-1">
          <p class="text-[13px]">{label[piece.kind]}</p>
          <p class="truncate text-[11px] text-faint" title={piece.place}>{piece.detail}{piece.bytes ? ` · ${bytes(piece.bytes)}` : ""} · {piece.place}</p>
        </div>
        <Button size="sm" disabled={working || app.running === inst.id} onclick={() => void bring(piece)}>Bring in</Button>
      </div>
    {/each}
    {#if working}
      <p class="text-[11px] text-faint">{progress?.text || "Copying"}</p>
    {/if}
  </section>
{/if}
