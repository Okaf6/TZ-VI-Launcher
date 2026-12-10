/**
 * The game's story recap: 93 main missions, five chapters (22, 13, 26, 25, 7).
 * A save is placed by its autosave title, so an older slot left in the folder does not count.
 */
export const CHAPTERS = [
  { n: 1, count: 22 },
  { n: 2, count: 13 },
  { n: 3, count: 26 },
  { n: 4, count: 25 },
  { n: 5, count: 7 },
] as const;

const STORY = [
  "Prologue",
  "Gone Fishing",
  "Gear Up",
  "Just a Scratch",
  "Lab Fees",
  "Unwanted Attention",
  "Pipework",
  "Hey Arnold!",
  "Island Dreams",
  "Feng Shui",
  "Coming Home",
  "Buck Me",
  "Clean Up After Donnie",
  "Down to Earth",
  "Clear Skies",
  "Day Release",
  "Swamped",
  "Don Gone",
  "Recalibration",
  "Tourist Trap",
  "Home Sweet Home",
  "Discharge Time",
  "What's in the Bag?",
  "Ambulance Chaser",
  "Just Moved In",
  "Girls' Trip",
  "Moses",
  "Daily Driver",
  "Slam Dunk",
  "Breakfast Run",
  "Coffee Break",
  "Afternoon Delight",
  "Thrillbillies",
  "Twist Wrist, Smash, Grab",
  "Checking Out",
  "Welcome to Vice City",
  "Dealer's Choice",
  "Meet the Heders",
  "Dubious Provenance",
  "Mami Knows Best",
  "South Leonida Real Estate",
  "Tyrone",
  "Here, Kitty Kitty",
  "Kitty Litter Labs",
  "Car Service",
  "Top Billing",
  "Boobie Time",
  "First Impressions",
  "Crosstown Traffic",
  "Credit Check",
  "Steal the Zorruso for Randy",
  "Sinfrontera National Bank",
  "Security Expert",
  "Ride or Die",
  "Company Property",
  "The Missing Link",
  "Safe Word",
  "Cooties",
  "Bricked Up",
  "Hidden Charges",
  "The Cartel Heist",
  "Ocean Beach",
  "Another Life",
  "Company Cars",
  "Lawyer Up",
  "Party Hard",
  "Heavy Lifting",
  "Photo/Shoot",
  "Making Gainz",
  "Watch It",
  "Cash Injections",
  "Amateur Hour",
  "Dirty Work",
  "Too Much Baggage",
  "Adventures in Babysitting",
  "Fresh Evidence",
  "Power Play",
  "Child's Play",
  "Headliners",
  "Close Surveillance",
  "Delivery Method",
  "Team Building",
  "Fully Catered",
  "VCIA Takedown",
  "Sunset",
  "Starting from Zero",
  "Bird in the Hand",
  "Taking Liberties",
  "VC Baby",
  "Doggie Bag",
  "Operation Savage Glory",
  "Protective Custody",
  "The End of the Road",
];

export const STORY_TOTAL = STORY.length;

function norm(s: string): string {
  return s
    .replace(/^\(Autosave\)\s*/i, "")
    .replace(/\s*\(\d{1,3}(?:\.\d)?\s*%\)\s*$/i, "")
    .replace(/['’]/g, "")
    .replace(/[^a-z0-9]+/gi, " ")
    .trim()
    .toLowerCase();
}

const INDEX = new Map(STORY.map((name, i) => [norm(name), i]));

export interface StoryPlace {
  /** 1-based place in the 93 main missions. */
  index: number;
  total: number;
  chapter: number;
  /**
   * The percent the game prints on the save slot (Moses is 31, not 27/93).
   * Null when no published save shows a percent for this name: the launcher does not invent one.
   */
  pct: number | null;
  name: string;
}

/**
 * The integer on the game's own save slot, from published save names.
 * Partner Progress shows a tenth under that (Lab Fees' slot says 6%, the stats line says 5.9%).
 * The slot number is the one next to the mission name.
 */
const SAVE_PCT: Record<string, number> = {
  "gone fishing": 3,
  "gear up": 4,
  "just a scratch": 5,
  "lab fees": 6,
  pipework: 7,
  "unwanted attention": 8,
  "hey arnold": 9,
  "island dreams": 10,
  "feng shui": 11,
  "coming home": 12,
  "clean up after donnie": 13,
  "buck me": 14,
  "down to earth": 15,
  "don gone": 20,
  recalibration: 20,
  "whats in the bag": 27,
  "just moved in": 28,
  "girls trip": 30,
  moses: 31,
  "slam dunk": 32,
  thrillbillies: 37,
  "afternoon delight": 38,
  "doggie bag": 96,
};

/** A save title that is the same mission under another name. */
const ALIAS: Record<string, string> = {
  "donnies drop": "clean up after donnie",
  "find donnies package": "clean up after donnie",
};

/**
 * Saves the game writes between main missions. `after` is the main mission they follow,
 * so the chapter bar stays put instead of going blank.
 */
const EXTRA: { name: string; after: string; pct: number | null }[] = [
  { name: "Building a Life", after: "clear skies", pct: 17 },
  { name: "Clock In", after: "clear skies", pct: 17 },
  { name: "Play Nurse", after: "moses", pct: 31 },
  { name: "Honest Abe", after: "operation savage glory", pct: 99 },
];

function chapterOf(index: number): number {
  let start = 0;
  for (const c of CHAPTERS) {
    if (index <= start + c.count) return c.n;
    start += c.count;
  }
  return CHAPTERS.length;
}

function atMain(i: number): StoryPlace {
  const index = i + 1;
  const key = norm(STORY[i] ?? "");
  return { index, total: STORY_TOTAL, chapter: chapterOf(index), pct: SAVE_PCT[key] ?? null, name: STORY[i] ?? "" };
}

/** Where a mission title sits, or null when it is not a story save the launcher knows. */
export function place(title: string): StoryPlace | null {
  const key = norm(title);
  if (!key) return null;
  const canon = ALIAS[key] ?? key;
  const i = INDEX.get(canon);
  if (i !== undefined) return atMain(i);
  const extra = EXTRA.find((e) => norm(e.name) === key);
  if (!extra) {
    // "Moses (part 2)" still places, on the longest story name inside the title.
    let best: string | null = null;
    for (const name of INDEX.keys()) {
      if (name.length >= 4 && key.includes(name) && (best === null || name.length > best.length)) best = name;
    }
    if (best) {
      const hit = INDEX.get(best);
      if (hit !== undefined) return atMain(hit);
    }
    return null;
  }
  const after = INDEX.get(extra.after);
  const index = after === undefined ? 1 : after + 1;
  return { index, total: STORY_TOTAL, chapter: chapterOf(index), pct: extra.pct, name: extra.name };
}

/** The newest story slot, not the first autosave by folder name. An older manual save stays behind.
 *  A built-in pack has no write time: its autosave is the place, as before. */
export function currentStory(slots: { name: string; title: string; at?: number }[]): { title: string; at: StoryPlace | null } {
  const sarc = slots.filter((s) => s.name.startsWith("SARC"));
  const timed = sarc.some((s) => (s.at ?? 0) > 0);
  if (!timed) {
    const autos = sarc.find((s) => /^\(Autosave\)/i.test(s.title));
    const at = autos ? place(autos.title) : null;
    if (autos && at) return { title: at.name, at };
  }
  const ranked = [...sarc].sort((a, b) => (b.at ?? 0) - (a.at ?? 0));
  for (const s of ranked) {
    const at = place(s.title);
    if (at) return { title: at.name, at };
  }
  const title = ranked[0]?.title.replace(/^\(Autosave\)\s*/i, "") ?? "";
  return { title, at: null };
}

/** How full one chapter's segment is, 0–100, for a place in the story. */
export function chapterFill(chapter: number, at: StoryPlace | null): number {
  let start = 0;
  for (const c of CHAPTERS) {
    if (c.n === chapter) {
      if (!at || at.index <= start) return 0;
      if (at.index >= start + c.count) return 100;
      return Math.round(((at.index - start) / c.count) * 100);
    }
    start += c.count;
  }
  return 0;
}
