// What a crash code or a crash log means, and the usual fix. The larp offsets are the ones
// larp's own README lists for its image (`larp-image-….dll+0x…`); the rest are Windows' and
// DirectX's own codes. Everything runs on this PC: nothing is sent anywhere.

export type CrashAction = "nv-heap" | "no-mods" | "clear-shaders" | "settings" | "game-folder" | "console";

export interface CrashRule {
  id: string;
  /** Short name, shown as the card's title. */
  title: string;
  /** The code or text it matches, shown as a chip. */
  code: string;
  /** larp: only larp builds report it this way. */
  larp?: boolean;
  test: (text: string) => boolean;
  means: string;
  fix: string[];
  actions?: CrashAction[];
}

const has = (...needles: string[]) => (t: string) => needles.some((n) => t.includes(n.toLowerCase()));
const code = (...codes: string[]) => (t: string) => codes.some((c) => t.includes(c.toLowerCase()));

/** Most specific first: larp's own offsets, then named failures, then the plain codes. */
export const RULES: CrashRule[] = [
  {
    id: "ttdb",
    title: "A graphics file is missing",
    code: "+0x3e42541",
    larp: true,
    test: has("+0x3e42541"),
    means: "The game stopped while loading data\\ttdb\\graphics\\ttdb_graphics.ttpf, which is missing or not whole (it should be 34,411,776 bytes).",
    fix: ["Copy that file back from a complete copy of the game, or re-check the game's files in the program you got them from.", "Then start again: nothing else needs to change."],
    actions: ["game-folder"],
  },
  {
    id: "resolution",
    title: "A custom resolution in settings.ini",
    code: "+0x247af2d",
    larp: true,
    test: has("+0x247af2d"),
    means: "settings.ini has a resolution = … line the game's interface cannot handle, so it stops on an assert.",
    fix: ["Remove the resolution line (in the build's Settings tab, set Resolution back to Default).", "Use the upscaler's scale in F10 to change the render size instead."],
    actions: ["settings"],
  },
  {
    id: "upscale-s",
    title: "Series S with the upscaler at 1.0",
    code: "+0x2219650",
    larp: true,
    test: has("+0x2219650"),
    means: "On the Series S picture the game cannot render at full size with upscaler_scale = 1.0.",
    fix: ["Set the upscaler scale to Quality or Performance in the build's Settings tab.", "Or start it as Series X (the console switch beside Play)."],
    actions: ["settings"],
  },
  {
    id: "mount",
    title: "The game's packages could not be opened",
    code: "+0x2237178",
    larp: true,
    test: has("+0x2237178", "+0x2237320"),
    means: "The game could not mount its .rpf packages. Usually game_scarlett_master.exe is not beside them, or the game folder is the wrong one.",
    fix: ["Check that the game folder in Settings holds game_scarlett_master.exe and the .rpf files together.", "Run the build's configure.cmd again if it has one."],
    actions: ["game-folder"],
  },
  {
    id: "truncated",
    title: "A game package is cut short",
    code: "+0x1ce6e13",
    larp: true,
    test: has("+0x1ce6e13", "+0x29defb1"),
    means: "One of the .rpf packages is shorter than it should be, so the game read past its end.",
    fix: ["Re-check the game's files (a force recheck in the program they came from) and let it repair them."],
    actions: ["game-folder"],
  },
  {
    id: "audio",
    title: "The sound device could not be set up",
    code: "+0x4dcbc9d",
    larp: true,
    test: has("+0x4dcbc9d"),
    means: "The game stopped while opening the sound device. Newer larp builds handle this; older ones stop.",
    fix: ["Update the build.", "If it still happens: in Windows' Sound settings, set spatial sound for your output to Windows Sonic for Headphones, start the game once, then turn it off again if you like."],
  },
  {
    id: "watchdog",
    title: "The game stopped answering for 30 seconds",
    code: "+0x2215c35",
    larp: true,
    test: has("+0x2215c35", "+0x23cf683"),
    means: "larp's watchdog ended the game after it hung for 30 seconds, often while shaders were still being built.",
    fix: ["Start again: the shaders built so far are kept, so it gets further each time.", "If it keeps happening at the same spot, set LARP_STACKS_AT_KILL=1 in the build's options to log where it hangs, for a bug report."],
  },
  {
    id: "device-removed",
    title: "The graphics card stopped (device removed)",
    code: "0x887A0005",
    test: code("0x887a0005", "dxgi_error_device_removed", "device removed"),
    means: "The card's driver reset the game's device. On NVIDIA cards with these builds it is most often the driver's shader cache running out of room; other causes are an unstable overclock, too little video memory, or a driver bug.",
    fix: [
      "NVIDIA: use the bigger shader cache fix (it raises the driver's shader heap for this card; Windows asks for Administrator once).",
      "Update the graphics driver.",
      "Lower texture quality or the stream budget if video memory is full, and undo any GPU overclock.",
    ],
    actions: ["nv-heap", "settings"],
  },
  {
    id: "device-hung",
    title: "The graphics card hung (device hung)",
    code: "0x887A0006",
    test: code("0x887a0006", "dxgi_error_device_hung"),
    means: "A shader ran too long and Windows reset the card. On AMD cards larp builds avoid one known cause by default (LARP_NO_LIVE_QUADS).",
    fix: ["Update the build and the graphics driver.", "Clear the build's shader cache so faulty pipelines are built again.", "If one shader keeps hanging, its 16-character hash can be skipped with LARP_LEAVE_OUT (see the build's read me)."],
    actions: ["clear-shaders"],
  },
  {
    id: "device-reset",
    title: "The graphics device was reset",
    code: "0x887A0007",
    test: code("0x887a0007", "dxgi_error_device_reset"),
    means: "Another program or the driver reset the card (a driver update, a crash elsewhere).",
    fix: ["Start the game again. If it repeats, update or reinstall the graphics driver."],
  },
  {
    id: "amd-compiler",
    title: "AMD's shader compiler crashed",
    code: "amdxc64",
    test: has("amdxc64"),
    means: "The crash is inside AMD's driver while it compiled a shader.",
    fix: ["Update the AMD driver.", "Clear the build's shader cache, then start again."],
    actions: ["clear-shaders"],
  },
  {
    id: "warm-bad",
    title: "Pipelines marked bad in the cache",
    code: "warm-bad",
    test: has("warm-bad"),
    means: "The build remembers pipelines that failed while warming up (warm-bad.txt) and skips them.",
    fix: ["After a driver update, clear the build's shader cache so they are tried again."],
    actions: ["clear-shaders"],
  },
  {
    id: "shader-replace",
    title: "Replacement shaders are missing",
    code: "shader-replace",
    test: (t) => t.includes("shader-replace") && /(missing|not found|no such|cannot find|could not)/.test(t),
    means: "The build ships fixed shaders in bin\\shader-replace and could not find them.",
    fix: ["Install the build again (Builds → its releases), so the folder is complete.", "Don't move larp.exe out of its bin folder."],
  },
  {
    id: "game-exe",
    title: "The game's files were not found",
    code: "game_scarlett_master.exe",
    test: (t) => t.includes("game_scarlett_master") && /(not found|missing|no such|cannot find|could not find)/.test(t),
    means: "The build was started without the game's own folder.",
    fix: ["Pick the game folder in Settings: the one with game_scarlett_master.exe and the .rpf packages."],
    actions: ["game-folder"],
  },
  {
    id: "memory",
    title: "Out of memory",
    code: "0x8007000E",
    test: (t) => code("0x8007000e", "e_outofmemory", "out of memory", "0xc0000017")(t),
    means: "Windows could not give the game more memory, or the card ran out of video memory.",
    fix: ["Close other programs (browsers, recorders) before playing.", "Let Windows manage the page file size, on a drive with free space.", "Lower texture quality; on 8 GB cards keep the stream budget at 2000–2500."],
    actions: ["settings"],
  },
  {
    id: "dll-missing",
    title: "A DLL is missing",
    code: "0xC0000135",
    test: code("0xc0000135", "status_dll_not_found", "-1073741515"),
    means: "Windows could not find a DLL the program needs, usually the Visual C++ runtime or a file of the build.",
    fix: ["Install Microsoft's Visual C++ 2015–2022 Redistributable (x64).", "Install the build again so none of its files are missing."],
  },
  {
    id: "illegal-instruction",
    title: "The CPU cannot run this program",
    code: "0xC000001D",
    test: code("0xc000001d", "illegal instruction", "-1073741795"),
    means: "The program uses CPU instructions (such as AVX2) this processor does not have.",
    fix: ["Check the build's requirements: most need a CPU with AVX2."],
  },
  {
    id: "heap",
    title: "Memory was damaged (heap corruption)",
    code: "0xC0000374",
    test: code("0xc0000374", "-1073740940"),
    means: "Something wrote over memory it did not own. A mod or a hook is the usual reason; unstable RAM or CPU overclocks are another.",
    fix: ["Start without mods. If it is fine then, turn them back on one by one to find the one at fault.", "Undo CPU or memory overclocks (XMP is usually fine)."],
    actions: ["no-mods"],
  },
  {
    id: "fail-fast",
    title: "The program stopped itself (fail fast)",
    code: "0xC0000409",
    test: code("0xc0000409", "-1073740791"),
    means: "Code detected a broken state and ended the program at once. Often from a mod, an overlay, or a runtime library.",
    fix: ["Start without mods.", "Turn off overlays (recording, FPS counters) for a test.", "Install the latest Visual C++ Redistributable (x64)."],
    actions: ["no-mods"],
  },
  {
    id: "stack-overflow",
    title: "Stack overflow",
    code: "0xC00000FD",
    test: code("0xc00000fd", "-1073741571"),
    means: "A function called itself too deep. Usually a bug in the build or a mod.",
    fix: ["Start without mods; if it still happens, report it to the build with the log."],
    actions: ["no-mods"],
  },
  {
    id: "cpp-exception",
    title: "An error nobody caught (C++ exception)",
    code: "0xE06D7363",
    test: code("0xe06d7363", "-529697949"),
    means: "Code threw an error that nothing handled. The log lines just before it usually say what failed.",
    fix: ["Read the last lines of the log in the Console.", "Start without mods to rule them out."],
    actions: ["console", "no-mods"],
  },
  {
    id: "breakpoint",
    title: "An assert or breakpoint was hit",
    code: "0x80000003",
    test: code("0x80000003", "-2147483645"),
    means: "The game or the build hit a check that should never fail.",
    fix: ["Read the log just before the stop in the Console; report it with the log if it repeats."],
    actions: ["console"],
  },
  {
    id: "access-violation",
    title: "Access violation",
    code: "0xC0000005",
    test: code("0xc0000005", "-1073741819", "access violation", "nothing mapped there"),
    means: "The game read or wrote memory that was not there. With these builds it is most often a mod, a damaged game file, or a part of the game the build does not handle yet.",
    fix: [
      "Start without mods. If that works, turn mods back on one at a time.",
      "Re-check the game's files.",
      "Update the build: crashes at a fixed spot are often fixed in a newer release.",
    ],
    actions: ["no-mods", "game-folder"],
  },
  {
    id: "killed",
    title: "Ended from outside",
    code: "0x40010004",
    test: code("0x40010004", "0xc000013a", "-1073741510"),
    means: "The program was closed by Windows, Task Manager, or a Ctrl+C, not by a crash.",
    fix: ["Nothing to fix if you closed it. Otherwise check for a tool that ends games (some overlays and anti-cheat services do)."],
  },
];

/** Every code-looking number in a text, as 0x and eight hex digits; negative exit codes too. */
export function codesIn(text: string): string[] {
  const out = new Set<string>();
  for (const m of text.matchAll(/0x([0-9a-f]{8})\b/gi)) out.add(`0x${m[1]!.toUpperCase()}`);
  for (const m of text.matchAll(/(?:exit(?:ed)?(?: with)?(?: code)?|code)[\s:=]+(-?\d{3,11})\b/gi)) {
    const n = Number(m[1]);
    if (Number.isFinite(n) && n !== 0) out.add(hexCode(n));
  }
  return [...out];
}

export function hexCode(n: number): string {
  return `0x${(n >>> 0).toString(16).toUpperCase().padStart(8, "0")}`;
}

/** The rules a text matches, most specific first. */
export function explain(text: string): CrashRule[] {
  const lower = text.toLowerCase();
  const hexes = codesIn(text).join(" ").toLowerCase();
  const all = `${lower}\n${hexes}`;
  return RULES.filter((r) => r.test(all));
}

/** larp's image offset (`larp-image-….dll+0x…`) of the first stack line, if there is one. */
export function larpOffset(text: string): string | null {
  return /larp-image-[0-9a-f]+\.dll(\+0x[0-9a-f]+)/i.exec(text)?.[1] ?? null;
}
