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
    .replace(/['’]/g, "")
    .replace(/[^a-z0-9]+/gi, " ")
    .trim()
    .toLowerCase();
}

const INDEX = new Map(STORY.map((name, i) => [norm(name), i]));

export interface StoryPlace {
  /** 1-based place in the 93. */
  index: number;
  total: number;
  chapter: number;
  /** 0–100, this mission's place in the whole story. */
  pct: number;
  name: string;
}

/** Where a mission title sits in the whole story, or null when it is not one of the 93. */
export function place(title: string): StoryPlace | null {
  const i = INDEX.get(norm(title));
  if (i === undefined) return null;
  const index = i + 1;
  let start = 0;
  let chapter = 1;
  for (const c of CHAPTERS) {
    if (index <= start + c.count) {
      chapter = c.n;
      break;
    }
    start += c.count;
  }
  return { index, total: STORY_TOTAL, chapter, pct: Math.round((index / STORY_TOTAL) * 100), name: STORY[i] ?? title };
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
