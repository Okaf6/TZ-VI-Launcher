<script lang="ts">
  import type { Snippet } from "svelte";

  type Tone = "neutral" | "accent" | "ok" | "warn" | "bad" | "info";
  interface Props {
    tone?: Tone;
    title?: string;
    children: Snippet;
  }
  let { tone = "neutral", title, children }: Props = $props();

  const tones: Record<Tone, string> = {
    neutral: "bg-white/5 text-muted ring-white/8",
    accent: "bg-accent-soft text-accent-strong ring-accent/30",
    ok: "bg-ok/12 text-ok ring-ok/25",
    warn: "bg-warn/12 text-warn ring-warn/25",
    bad: "bg-bad/12 text-bad ring-bad/25",
    info: "bg-info/12 text-info ring-info/25",
  };
</script>

<span {title} class="inline-flex h-5 items-center gap-1 rounded px-1.5 text-[10px] font-bold tracking-[0.08em] uppercase ring-1 ring-inset whitespace-nowrap {tones[tone]}">
  {@render children()}
</span>
