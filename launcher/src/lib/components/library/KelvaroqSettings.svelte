<script lang="ts">
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { Install, KelvaroqField } from "$lib/types";
  import Select from "$lib/components/ui/Select.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";

  interface Props {
    inst: Install;
    group: string;
    query: string;
    changedOnly: boolean;
  }
  let { inst, group, query, changedOnly }: Props = $props();

  let fields = $state<KelvaroqField[]>([]);

  const shown = $derived(
    fields.filter((f) => {
      if (f.group !== group) return false;
      const q = query.trim().toLowerCase();
      if (q && !f.label.toLowerCase().includes(q) && !f.key.toLowerCase().includes(q)) return false;
      if (changedOnly && (f.value === "" || f.value === f.default)) return false;
      return true;
    }),
  );

  async function load() {
    const next = await api.kelvaroqGraphics(inst.id).catch(() => null);
    if (next) fields = next;
  }

  async function save(key: string, value: string) {
    const next = await app.run(() => api.setKelvaroqGraphics(inst.id, key, value));
    if (next) fields = next;
  }

  $effect(() => {
    void inst.id;
    void load();
  });
</script>

{#if shown.length}
  <section class="panel flex flex-col divide-y divide-line p-0!">
    {#each shown as f (f.key)}
      <div class="flex items-center gap-4 px-5 py-3">
        <div class="min-w-0 flex-1">
          <p class="text-[13px]">{f.label}</p>
          <p class="text-[11px] text-faint">{f.key}{f.value === "" ? ` · default ${f.default || "Kelvaroq's own"}` : ""}</p>
        </div>
        {#if f.kind === "switch"}
          <Switch label={f.label} checked={f.value === "" ? f.default === "true" : f.value === "true"} onChange={(on) => void save(f.key, on ? "true" : "false")} />
        {:else if f.kind === "number"}
          <label class="field w-24">
            <input
              type="number"
              value={f.value || f.default}
              onchange={(e) => void save(f.key, e.currentTarget.value)}
            />
          </label>
        {:else}
          <Select
            value={f.value || f.default}
            options={f.choices.map((c) => ({ value: c, label: c }))}
            onChange={(v) => void save(f.key, v)}
          />
        {/if}
      </div>
    {/each}
  </section>
{/if}
