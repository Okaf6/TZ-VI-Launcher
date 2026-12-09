// Friendly names for settings keys, shared by the build's option lists.

const NAMES: Record<string, string> = {
  frame_rate: "Frame rate cap",
  stream_budget: "Texture streaming budget",
  wave_lanes: "Shader wave width",
  darner_mouse: "Darner-style mouse",
  fsr_fg_version: "FSR frame generation version",
  gpu_debug: "GPU crash details",
  mesh_counts: "Mesh counts",
  heap_first_lane: "AMD RX 6000 crash fix",
  desired_fps: "Desired FPS",
  nvapi_cvv: "NVIDIA upload heap (CVV)",
  bvh_quality: "Ray tracing scene detail (BVH)",
  ssro_sample_count: "Screen-space reflection samples",
  vrs_enabled: "Variable rate shading",
  taa: "TAA",
};
const WORDS: Record<string, string> = {
  fsr: "FSR",
  fg: "frame generation",
  gpu: "GPU",
  rt: "Ray tracing",
  vram: "VRAM",
  dlss: "DLSS",
  hdr: "HDR",
  amd: "AMD",
  fps: "FPS",
  ui: "UI",
  hud: "HUD",
  lod: "LOD",
  msaa: "MSAA",
  pom: "Parallax",
  hd: "HD",
  res: "resolution",
  div: "divider",
};

export function settingLabel(key: string): string {
  if (NAMES[key]) return NAMES[key];
  const s = key
    .split(/[_-]/)
    .map((w) => WORDS[w.toLowerCase()] ?? w)
    .join(" ");
  return s.charAt(0).toUpperCase() + s.slice(1);
}
