<script lang="ts">
  import { Palette } from "@lucide/svelte";
  import { api, type Choices } from "$lib/api/commands";
  import { app } from "$lib/stores/app.svelte";
  import type { Accent } from "$lib/types";
  import { THEMES, themeOf, type Theme } from "$lib/services/themes";

  const c = $derived(app.status?.config);
  let shelf = $state<"all" | Theme["group"]>("all");
  const shown = $derived(shelf === "all" ? THEMES : THEMES.filter((t) => t.group === shelf));
  const current = $derived(themeOf(c?.theme));

  const accents: { value: Accent; color: string }[] = [
    { value: "violet", color: "#8b7cf6" },
    { value: "pink", color: "#ec5fa4" },
    { value: "cyan", color: "#22b8cf" },
    { value: "lime", color: "#7cc84a" },
    { value: "amber", color: "#e8a33d" },
  ];
  const shelves: { id: "all" | Theme["group"]; label: string }[] = [
    { id: "all", label: "All" },
    { id: "dark", label: "Dark" },
    { id: "light", label: "Light" },
    { id: "layout", label: "Layout" },
  ];

  async function save(choices: Choices) {
    const s = await app.run(() => api.setChoices(choices));
    if (s) app.apply(s);
  }
</script>

<div class="page-glow h-full overflow-y-auto px-8 pt-8 pb-10">
  <h1 class="page-title flex items-center gap-3"><span class="icon-well"><Palette /></span>Themes</h1>
  <p class="mt-1 mb-5 max-w-2xl text-muted">Colours, type, and on some of them where the sidebar sits. Play, saves, mods and settings do the same thing on every one. {THEMES.length} looks.</p>

  <div class="mb-5 flex flex-wrap gap-1.5" role="tablist" aria-label="Which looks">
    {#each shelves as s (s.id)}
      <button
        type="button"
        role="tab"
        aria-selected={shelf === s.id}
        onclick={() => (shelf = s.id)}
        class="rounded-md border px-3 py-1.5 text-[11px] font-bold tracking-[0.12em] uppercase transition-colors {shelf === s.id ? 'border-accent/50 bg-accent-soft text-fg' : 'border-line text-muted hover:text-fg'}"
      >{s.label}</button>
    {/each}
  </div>

  <div class="grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-2.5">
    {#each shown as t (t.id)}
      {@const on = current.id === t.id}
      <button
        type="button"
        aria-pressed={on}
        onclick={() => void save(t.keepAccent ? { theme: t.id } : { theme: t.id, accent: t.accent })}
        class="panel flex items-start gap-3 px-3 py-3 text-left transition-colors {on ? 'border-accent/60 bg-accent-soft' : 'hover:border-line-strong'}"
      >
        <span class="grid size-11 shrink-0 grid-cols-3 overflow-hidden rounded-md ring-1 ring-white/15">
          {#each t.swatch as color (color)}<span style:background={color}></span>{/each}
        </span>
        <span class="min-w-0">
          <span class="flex items-center gap-2">
            <span class="font-display text-[18px] leading-none font-bold tracking-wide uppercase">{t.name}</span>
            {#if on}<span class="text-[10px] font-bold tracking-[0.12em] text-accent-strong uppercase">On</span>{/if}
          </span>
          <span class="mt-1 block text-[12px] leading-snug text-muted">{t.line}</span>
        </span>
      </button>
    {/each}
  </div>

  {#if current.keepAccent && c}
    <div class="mt-6 flex items-center gap-3">
      <p class="text-xs text-muted">Accent on {current.name}</p>
      <div class="flex gap-2" role="radiogroup" aria-label="Accent">
        {#each accents as a (a.value)}
          <button
            type="button"
            role="radio"
            aria-checked={c.accent === a.value}
            aria-label={a.value}
            onclick={() => void save({ accent: a.value })}
            class="size-6 rounded-full border-2 transition-transform hover:scale-110 {c.accent === a.value ? 'border-fg' : 'border-transparent'}"
            style:background={a.color}
          ></button>
        {/each}
      </div>
    </div>
  {/if}
</div>
