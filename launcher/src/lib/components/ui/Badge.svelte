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
    neutral: "bg-surface-3 text-muted",
    accent: "bg-accent-soft text-accent-strong",
    ok: "bg-ok/12 text-ok",
    warn: "bg-warn/12 text-warn",
    bad: "bg-bad/12 text-bad",
    info: "bg-info/12 text-info",
  };
</script>

<span {title} class="inline-flex h-5 items-center gap-1 rounded px-1.5 text-[11px] font-semibold whitespace-nowrap {tones[tone]}">
  {@render children()}
</span>
