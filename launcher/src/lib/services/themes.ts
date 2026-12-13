// The window's looks. A theme changes colours, type and sometimes where the sidebar sits.
// It never changes what a button does.

export interface Theme {
  id: string;
  name: string;
  line: string;
  /** Where the sidebar sits, and how tight the type is. */
  layout: "default" | "rail" | "top" | "compact" | "right" | "wide";
  /** Dark or light page. Layout themes say which of those they are. */
  scheme: "dark" | "light";
  /** Which shelf the Themes page puts it on. */
  group: "dark" | "light" | "layout";
  accent: "violet" | "pink" | "cyan" | "lime" | "amber";
  /** When set, the accent dots stay as they are. Otherwise the theme brings its own. */
  keepAccent?: boolean;
  swatch: [string, string, string];
}

export const THEMES: Theme[] = [
  { id: "night", name: "Night", line: "Black glass, purple only on the controls. The launcher's own look.", layout: "default", scheme: "dark", group: "dark", accent: "violet", keepAccent: true, swatch: ["#070708", "#141416", "#8b6cff"] },
  { id: "dusk", name: "Dusk", line: "Warmer dark, a pink light, softer corners.", layout: "default", scheme: "dark", group: "dark", accent: "pink", swatch: ["#140d12", "#241820", "#ec5fa4"] },
  { id: "harbor", name: "Harbor", line: "Deep blue and a cyan accent.", layout: "default", scheme: "dark", group: "dark", accent: "cyan", swatch: ["#071018", "#10202c", "#22b8cf"] },
  { id: "ink", name: "Ink", line: "True black, a single blue.", layout: "default", scheme: "dark", group: "dark", accent: "cyan", swatch: ["#000000", "#111114", "#4c8dff"] },
  { id: "slate", name: "Slate", line: "Cool gray, quiet blue.", layout: "default", scheme: "dark", group: "dark", accent: "cyan", swatch: ["#121418", "#1c2128", "#8eb4d4"] },
  { id: "midnight", name: "Midnight", line: "Navy and a gold line.", layout: "default", scheme: "dark", group: "dark", accent: "amber", swatch: ["#070b16", "#12182a", "#e2b657"] },
  { id: "glacier", name: "Glacier", line: "Ice blue on a cold dark.", layout: "default", scheme: "dark", group: "dark", accent: "cyan", swatch: ["#071016", "#102028", "#9ee7ff"] },
  { id: "ocean", name: "Ocean", line: "Teal water, deep cards.", layout: "default", scheme: "dark", group: "dark", accent: "cyan", swatch: ["#061412", "#0e2422", "#2ec4b6"] },
  { id: "moss", name: "Moss", line: "Forest green, a soft lime.", layout: "default", scheme: "dark", group: "dark", accent: "lime", swatch: ["#0c100c", "#182018", "#8fbf6a"] },
  { id: "olive", name: "Olive", line: "Army green and brass.", layout: "default", scheme: "dark", group: "dark", accent: "amber", swatch: ["#12140c", "#222418", "#c6b15a"] },
  { id: "wine", name: "Wine", line: "Burgundy cards, a rose light.", layout: "default", scheme: "dark", group: "dark", accent: "pink", swatch: ["#14080c", "#2a1218", "#e06a8a"] },
  { id: "plum", name: "Plum", line: "Purple dark, a lilac accent.", layout: "default", scheme: "dark", group: "dark", accent: "violet", swatch: ["#100818", "#221432", "#c084fc"] },
  { id: "neon", name: "Neon", line: "Black with magenta and cyan.", layout: "default", scheme: "dark", group: "dark", accent: "pink", swatch: ["#050508", "#140818", "#ff2bd6"] },
  { id: "blood", name: "Blood", line: "Near-black and a red mark.", layout: "default", scheme: "dark", group: "dark", accent: "pink", swatch: ["#0c0808", "#1c1010", "#ef4444"] },
  { id: "ember", name: "Ember", line: "Charcoal and amber, rounder cards.", layout: "default", scheme: "dark", group: "dark", accent: "amber", swatch: ["#120e0b", "#241910", "#e8a33d"] },
  { id: "copper", name: "Copper", line: "Brown metal, a warm highlight.", layout: "default", scheme: "dark", group: "dark", accent: "amber", swatch: ["#140e0c", "#2a1c16", "#d4896a"] },
  { id: "rust", name: "Rust", line: "Burnt orange on dark brown.", layout: "default", scheme: "dark", group: "dark", accent: "amber", swatch: ["#140c08", "#2c1810", "#f0732f"] },
  { id: "sunset", name: "Sunset", line: "Orange into pink, on a dark sky.", layout: "default", scheme: "dark", group: "dark", accent: "amber", swatch: ["#140c10", "#2a1420", "#ff7a45"] },
  { id: "noir", name: "Noir", line: "Black, white, and a silver line. Almost no colour.", layout: "default", scheme: "dark", group: "dark", accent: "violet", swatch: ["#0a0a0a", "#1a1a1a", "#d4d4d4"] },
  { id: "signal", name: "Signal", line: "High contrast. Lime on black, sharp corners.", layout: "default", scheme: "dark", group: "dark", accent: "lime", swatch: ["#050605", "#101410", "#7CFF4A"] },
  { id: "terminal", name: "Terminal", line: "Phosphor green, monospace titles, square panels.", layout: "default", scheme: "dark", group: "dark", accent: "lime", swatch: ["#050a06", "#07140c", "#39ff6a"] },

  { id: "paper", name: "Paper", line: "Ink on a warm page.", layout: "default", scheme: "light", group: "light", accent: "violet", swatch: ["#f4f1ea", "#fffdf8", "#6d4aff"] },
  { id: "sand", name: "Sand", line: "A tan page and a brown accent.", layout: "default", scheme: "light", group: "light", accent: "amber", swatch: ["#f3ead8", "#fffaf0", "#b5682a"] },
  { id: "snow", name: "Snow", line: "Cool white and a blue line.", layout: "default", scheme: "light", group: "light", accent: "cyan", swatch: ["#f3f6f8", "#ffffff", "#1d6fbf"] },
  { id: "rose", name: "Rose", line: "A pale pink page.", layout: "default", scheme: "light", group: "light", accent: "pink", swatch: ["#fbeff2", "#fff8f9", "#d63d6e"] },
  { id: "matcha", name: "Matcha", line: "A pale green page.", layout: "default", scheme: "light", group: "light", accent: "lime", swatch: ["#eef4ea", "#fbfdf8", "#3d7a3a"] },
  { id: "fog", name: "Fog", line: "Soft gray, low contrast.", layout: "default", scheme: "light", group: "light", accent: "violet", swatch: ["#e6e7ea", "#f4f5f6", "#5b5e6a"] },
  { id: "lavender", name: "Lavender", line: "A light lilac page.", layout: "default", scheme: "light", group: "light", accent: "violet", swatch: ["#f3eef8", "#fbf8ff", "#7c4dff"] },
  { id: "newsprint", name: "Newsprint", line: "A tight light page, with serif titles.", layout: "compact", scheme: "light", group: "light", accent: "amber", swatch: ["#f2efe6", "#faf8f2", "#1a1a1a"] },

  { id: "compact", name: "Compact", line: "Night colours, tighter type and padding.", layout: "compact", scheme: "dark", group: "layout", accent: "violet", keepAccent: true, swatch: ["#070708", "#141416", "#a1a1aa"] },
  { id: "poster", name: "Poster", line: "An icon rail and much larger page titles.", layout: "rail", scheme: "dark", group: "layout", accent: "violet", swatch: ["#0a0a0c", "#1a1028", "#c4b5fd"] },
  { id: "billboard", name: "Billboard", line: "The icon rail, in red and black.", layout: "rail", scheme: "dark", group: "layout", accent: "pink", swatch: ["#0c0808", "#1c1012", "#ff3b3b"] },
  { id: "arcade", name: "Arcade", line: "The icon rail, phosphor on black.", layout: "rail", scheme: "dark", group: "layout", accent: "lime", swatch: ["#050805", "#101610", "#39ff6a"] },
  { id: "deck", name: "Deck", line: "Pages across the top. The stage is full width.", layout: "top", scheme: "dark", group: "layout", accent: "cyan", swatch: ["#0b1018", "#152033", "#5fd8ea"] },
  { id: "cockpit", name: "Cockpit", line: "Pages across the top, amber on charcoal.", layout: "top", scheme: "dark", group: "layout", accent: "amber", swatch: ["#12100c", "#241e16", "#e8a33d"] },
  { id: "shelf", name: "Shelf", line: "The sidebar moves to the right.", layout: "right", scheme: "dark", group: "layout", accent: "amber", swatch: ["#12100e", "#241c16", "#e0a060"] },
  { id: "gallery", name: "Gallery", line: "A light page, sidebar on the right.", layout: "right", scheme: "light", group: "layout", accent: "violet", swatch: ["#f6f3ee", "#fffdfb", "#5b4b8a"] },
  { id: "studio", name: "Studio", line: "Wider stage, softer dark, larger titles.", layout: "wide", scheme: "dark", group: "layout", accent: "violet", swatch: ["#101014", "#1c1c24", "#a78bfa"] },
  { id: "marquee", name: "Marquee", line: "Wide stage and very large titles.", layout: "wide", scheme: "dark", group: "layout", accent: "pink", swatch: ["#100810", "#24141e", "#ff5fa2"] },
  { id: "blueprint", name: "Blueprint", line: "Square panels, blue on blue.", layout: "default", scheme: "dark", group: "layout", accent: "cyan", swatch: ["#0a1c3a", "#123056", "#7dd3fc"] },
  { id: "carbon", name: "Carbon", line: "Graphite, tight type, thin lines.", layout: "compact", scheme: "dark", group: "layout", accent: "cyan", swatch: ["#161616", "#222222", "#9aa0a6"] },
  { id: "pocket", name: "Pocket", line: "Harbor colours, packed tight.", layout: "compact", scheme: "dark", group: "layout", accent: "cyan", swatch: ["#071018", "#10202c", "#7dd3e0"] },
];

export function themeOf(id: string | undefined): Theme {
  return THEMES.find((t) => t.id === id) ?? THEMES[0]!;
}
