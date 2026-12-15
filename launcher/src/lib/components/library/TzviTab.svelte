<script lang="ts">
  import { api } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { BuildPrefs, Install, SimStatus } from "$lib/types";
  import { isRevive, vodkaOrLarp } from "$lib/services/builds";
  import Select from "$lib/components/ui/Select.svelte";
  import Switch from "$lib/components/ui/Switch.svelte";

  let { inst }: { inst: Install } = $props();
  const p = $derived(inst.prefs);
  let status = $state<SimStatus | null>(null);
  let cap = $state(150);

  $effect(() => {
    cap = Math.min(250, Math.max(70, p.sim_cap_ms || 150));
  });

  const family = $derived(vodkaOrLarp(inst) ? "vodka" : isRevive(inst) ? "revive" : "");

  $effect(() => {
    const id = inst.id;
    if (family !== "vodka") return;
    let stop = false;
    const pull = () => {
      void api.simStatus(id).then((s) => {
        if (!stop && inst.id === id) status = s;
      }).catch(() => undefined);
    };
    pull();
    const timer = setInterval(pull, 2000);
    return () => {
      stop = true;
      clearInterval(timer);
    };
  });

  async function save(change: Partial<BuildPrefs>) {
    const i = await app.run(() =>
      api.setLaunch({
        id: inst.id,
        launch: inst.launch,
        exe: inst.exe,
        args: inst.args,
        prefs: { ...p, sim_patch: p.sim_patch ?? false, sim_cap_ms: p.sim_cap_ms || 150, ...change },
      }),
    );
    if (i) app.replaceInstall(i);
    if (family === "vodka") status = await api.simStatus(inst.id).catch(() => status);
  }

  function commitCap(raw: string) {
    const n = Math.round(Number(raw) / 10) * 10;
    if (!Number.isFinite(n)) return;
    const next = Math.min(250, Math.max(70, n));
    cap = next;
    void save({ sim_cap_ms: next });
  }
</script>

<div class="mx-auto flex max-w-2xl flex-col gap-4">
  {#if family === "vodka"}
  <section class="panel">
    <div class="px-5 py-4">
      <h2 class="text-[15px] font-semibold">Simulation patch</h2>
      <p class="mt-1.5 text-[13px] leading-relaxed text-muted">
        The game will not simulate more than 67 ms in one step. Under 15 fps the world falls behind real time and looks slow. This raises that cap while vodka or larp is running. The frame rate stays the same, and nothing is written to disk. It only applies when the loaded image is the Xbox Series 1.0.2.1 build it knows.
      </p>
    </div>
    <div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 border-t border-white/6 px-5 py-4">
      <div>
        <p class="text-[13px]">Raise the simulation step cap</p>
        <p class="mt-0.5 text-[12px] text-faint">Off leaves the game's own 66.67 ms cap. On uses the value below, from the moment the title is in memory.</p>
      </div>
      <Switch label="Simulation patch" checked={!!p.sim_patch} onChange={(v) => void save({ sim_patch: v })} />
    </div>
    <div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 border-t border-white/6 px-5 py-4">
      <div>
        <p class="text-[13px]">Maximum step</p>
        <p class="mt-0.5 text-[12px] text-faint">70 to 250 ms. 150 is the usual cap. A very long step can make physics less stable.</p>
      </div>
      <label class="flex items-center gap-2 text-[13px] text-muted">
        <input
          type="number"
          min="70"
          max="250"
          step="10"
          value={cap}
          class="h-8 w-20 rounded-lg border border-white/10 bg-white/6 px-2 text-right tabular text-fg"
          onchange={(e) => commitCap(e.currentTarget.value)}
        />
        ms
      </label>
    </div>
    {#if status}
      <p class="border-t border-white/6 px-5 py-3 text-[12.5px] text-muted">{status.message}</p>
    {/if}
  </section>
  {:else if family === "revive"}
  <section class="panel">
    <div class="px-5 py-4">
      <h2 class="text-[15px] font-semibold">ReVive fixes</h2>
      <p class="mt-1.5 text-[13px] leading-relaxed text-muted">
        These are the same fixes ReVive applies on its own Fix problems page. Play writes them into ReVive's settings, with this launcher's game folder, Series S or X, and the frame rate from Picture. Left alone, ReVive keeps its own default.
      </p>
    </div>
    <div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 border-t border-white/6 px-5 py-4">
      <div>
        <p class="text-[13px]">Stutters while driving</p>
        <p class="mt-0.5 text-[12px] text-faint">A shader that is still compiling waits at most this long, then the frame continues.</p>
      </div>
      <Select
        class="w-40"
        label="Pipeline wait"
        value={p.fix_pipeline_ms || ""}
        options={[
          { value: "", label: "Wait until made" },
          { value: "8", label: "8 ms" },
          { value: "4", label: "4 ms" },
        ]}
        onChange={(v) => void save({ fix_pipeline_ms: v })}
      />
    </div>
    <div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 border-t border-white/6 px-5 py-4">
      <div>
        <p class="text-[13px]">CPU cores</p>
        <p class="mt-0.5 text-[12px] text-faint">Fast cores is ReVive's default. Let Windows place them on an Intel chip with E-cores. One die is for a Ryzen with two core groups.</p>
      </div>
      <Select
        class="w-44"
        label="CPU cores"
        value={p.fix_cores || ""}
        options={[
          { value: "", label: "Fast cores" },
          { value: "free", label: "Let Windows place" },
          { value: "ccd", label: "One die" },
        ]}
        onChange={(v) => void save({ fix_cores: v })}
      />
    </div>
    <div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 border-t border-white/6 px-5 py-4">
      <div>
        <p class="text-[13px]">Cutscenes with frame generation</p>
        <p class="mt-0.5 text-[12px] text-faint">Turns off the separate HUD picture. The HUD can smear a little in the generated frames.</p>
      </div>
      <Switch label="HUD capture off" checked={!!p.fix_fg_hudless} onChange={(v) => void save({ fix_fg_hudless: v })} />
    </div>
    <div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-6 border-t border-white/6 px-5 py-4">
      <div>
        <p class="text-[13px]">Record a lost device</p>
        <p class="mt-0.5 text-[12px] text-faint">When the card drops the device, the driver writes what it was doing into the run log. It costs a little speed.</p>
      </div>
      <Switch label="Record a lost device" checked={!!p.fix_dred} onChange={(v) => void save({ fix_dred: v })} />
    </div>
  </section>
  {/if}
</div>
