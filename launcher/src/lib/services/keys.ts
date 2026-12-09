// Key names as larp's controls.ini spells them, and how the window shows and captures them.

const CODES: Record<string, string> = {
  Space: "SPACE",
  ShiftLeft: "SHIFT",
  ShiftRight: "SHIFT",
  ControlLeft: "CTRL",
  ControlRight: "CTRL",
  AltLeft: "ALT",
  AltRight: "ALT",
  Tab: "TAB",
  Enter: "ENTER",
  NumpadEnter: "ENTER",
  Escape: "ESC",
  Backspace: "BACKSPACE",
  ArrowUp: "UP",
  ArrowDown: "DOWN",
  ArrowLeft: "LEFT",
  ArrowRight: "RIGHT",
  CapsLock: "CAPSLOCK",
  Insert: "INSERT",
  Delete: "DELETE",
  Home: "HOME",
  End: "END",
  PageUp: "PAGEUP",
  PageDown: "PAGEDOWN",
  NumpadMultiply: "NUMMULTIPLY",
  NumpadAdd: "NUMADD",
  NumpadSubtract: "NUMSUBTRACT",
  NumpadDecimal: "NUMDECIMAL",
  NumpadDivide: "NUMDIVIDE",
  Minus: "MINUS",
  Equal: "EQUALS",
  Comma: "COMMA",
  Period: "PERIOD",
  Slash: "SLASH",
  Semicolon: "SEMICOLON",
  BracketLeft: "LBRACKET",
  BracketRight: "RBRACKET",
  Backslash: "BACKSLASH",
  Backquote: "GRAVE",
  Quote: "QUOTE",
};

/** The larp name of a pressed key, or null when larp has none for it. */
export function keyName(e: KeyboardEvent): string | null {
  const c = e.code;
  if (/^Key[A-Z]$/.test(c)) return c.slice(3);
  if (/^Digit[0-9]$/.test(c)) return c.slice(5);
  if (/^Numpad[0-9]$/.test(c)) return `NUM${c.slice(6)}`;
  if (/^F([1-9]|1[0-2])$/.test(c)) return c;
  return CODES[c] ?? null;
}

/** The larp name of a mouse button (0 left … 4 the second side button). */
export function mouseName(button: number): string | null {
  return button >= 0 && button <= 4 ? `MOUSE${button + 1}` : null;
}

const SHOWN: Record<string, string> = {
  MOUSE1: "Left mouse",
  MOUSE2: "Right mouse",
  MOUSE3: "Middle mouse",
  MOUSE4: "Mouse 4",
  MOUSE5: "Mouse 5",
  SPACE: "Space",
  SHIFT: "Shift",
  LSHIFT: "Left Shift",
  RSHIFT: "Right Shift",
  CTRL: "Ctrl",
  LCTRL: "Left Ctrl",
  RCTRL: "Right Ctrl",
  ALT: "Alt",
  LALT: "Left Alt",
  RALT: "Right Alt",
  TAB: "Tab",
  ENTER: "Enter",
  ESC: "Esc",
  BACKSPACE: "Backspace",
  UP: "↑",
  DOWN: "↓",
  LEFT: "←",
  RIGHT: "→",
  CAPSLOCK: "Caps Lock",
  INSERT: "Insert",
  DELETE: "Delete",
  HOME: "Home",
  END: "End",
  PAGEUP: "Page Up",
  PAGEDOWN: "Page Down",
  NUMMULTIPLY: "Num *",
  NUMADD: "Num +",
  NUMSUBTRACT: "Num −",
  NUMDECIMAL: "Num .",
  NUMDIVIDE: "Num /",
  MINUS: "−",
  EQUALS: "=",
  COMMA: ",",
  PERIOD: ".",
  SLASH: "/",
  SEMICOLON: ";",
  LBRACKET: "[",
  RBRACKET: "]",
  BACKSLASH: "\\",
  GRAVE: "`",
  QUOTE: "'",
};

export function keyLabel(name: string): string {
  if (/^NUM[0-9]$/.test(name)) return `Num ${name.slice(3)}`;
  return SHOWN[name] ?? name;
}

/** "W, UP" → ["W", "UP"]; "none" → []. */
export function keysOf(value: string): string[] {
  return value
    .split(",")
    .map((k) => k.trim())
    .filter((k) => k && k.toLowerCase() !== "none");
}

export function valueOf(keys: string[]): string {
  return keys.length ? keys.join(", ") : "none";
}

export const GROUPS = ["On foot", "Aim and weapons", "Driving", "Aircraft", "Menus and phone", "Camera and puzzles"] as const;

/**
 * Where an action counts: a key used by two actions that count in the same place is a
 * conflict. On foot, in a vehicle and in an aircraft the menus, the camera and getting in and
 * out work too; moving drives the vehicle with keyboard driving on.
 */
export function contexts(action: { key: string; group: string }): string[] {
  const out: string[] = [];
  const g = action.group;
  const menus = g === "Menus and phone";
  const camera = g === "Camera and puzzles";
  if (g === "On foot" || g === "Aim and weapons" || menus || camera) out.push("on foot");
  if (g === "Driving" || action.key.startsWith("move_") || action.key === "enter_vehicle" || menus || camera) out.push("in a vehicle");
  if (g === "Aircraft" || action.key === "enter_vehicle" || menus) out.push("in an aircraft");
  return out;
}

/** For each action, the other actions that share one of its keys where both count. */
export function conflicts(actions: { key: string; group: string; label: string }[], values: Record<string, string>): Record<string, Record<string, string[]>> {
  const seen: Record<string, { action: string; label: string }[]> = {};
  for (const a of actions) {
    for (const where of contexts(a)) {
      for (const k of keysOf(values[a.key] ?? "none")) {
        (seen[`${where}|${k}`] ??= []).push({ action: a.key, label: a.label });
      }
    }
  }
  const out: Record<string, Record<string, string[]>> = {};
  for (const [slot, users] of Object.entries(seen)) {
    if (users.length < 2) continue;
    const [where, key] = slot.split("|") as [string, string];
    for (const u of users) {
      const others = users.filter((o) => o.action !== u.action).map((o) => `${o.label} (${where})`);
      const byKey = (out[u.action] ??= {});
      byKey[key] = [...(byKey[key] ?? []), ...others];
    }
  }
  return out;
}
