// Turns a build's README into blocks the page draws itself. Nothing is ever put into the page
// as HTML, so a README can't run anything or style the window.

export type Inline =
  | { t: "text"; v: string }
  | { t: "code"; v: string }
  | { t: "bold"; v: string }
  | { t: "link"; v: string; href: string };

export type Block =
  | { t: "h"; level: 1 | 2 | 3; v: Inline[] }
  | { t: "p"; v: Inline[] }
  | { t: "pre"; v: string; plain: boolean }
  | { t: "list"; ordered: boolean; items: Inline[][] }
  | { t: "quote"; v: Inline[] }
  | { t: "rule" };

const URL_RE = /https?:\/\/[^\s<>()"'`]+[^\s<>()"'`.,;:!?]/g;

/** Bare URLs in plain text become links. */
function linkify(s: string): Inline[] {
  const out: Inline[] = [];
  let at = 0;
  for (const m of s.matchAll(URL_RE)) {
    if (m.index > at) out.push({ t: "text", v: s.slice(at, m.index) });
    out.push({ t: "link", v: m[0], href: m[0] });
    at = m.index + m[0].length;
  }
  if (at < s.length) out.push({ t: "text", v: s.slice(at) });
  return out;
}

/** `code`, **bold**, [text](url), ![alt](img) and bare URLs. */
export function inline(s: string): Inline[] {
  const out: Inline[] = [];
  const re = /`([^`]+)`|\*\*([^*]+)\*\*|__([^_]+)__|!\[([^\]]*)\]\([^)]*\)|\[([^\]]+)\]\(([^)\s]+)[^)]*\)/g;
  let at = 0;
  for (const m of s.matchAll(re)) {
    if (m.index > at) out.push(...linkify(s.slice(at, m.index)));
    if (m[1] !== undefined) out.push({ t: "code", v: m[1] });
    else if (m[2] !== undefined || m[3] !== undefined) out.push({ t: "bold", v: m[2] ?? m[3] ?? "" });
    else if (m[4] !== undefined) {
      if (m[4]) out.push({ t: "text", v: m[4] });
    } else if (m[5] !== undefined) {
      const href = m[6] ?? "";
      out.push(/^https?:\/\//.test(href) ? { t: "link", v: m[5], href } : { t: "text", v: m[5] });
    }
    at = m.index + m[0].length;
  }
  if (at < s.length) out.push(...linkify(s.slice(at)));
  return out;
}

export function parseMarkdown(text: string): Block[] {
  const lines = text.replace(/<!--[\s\S]*?-->/g, "").split("\n");
  const blocks: Block[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length) blocks.push({ t: "p", v: inline(para.join(" ")) });
    para = [];
  };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i] ?? "";
    const trimmed = line.trim();
    if (trimmed.startsWith("```") || trimmed.startsWith("~~~")) {
      flush();
      const fence = trimmed.slice(0, 3);
      const code: string[] = [];
      for (i++; i < lines.length && !(lines[i] ?? "").trim().startsWith(fence); i++) code.push(lines[i] ?? "");
      blocks.push({ t: "pre", v: code.join("\n"), plain: false });
      continue;
    }
    if (!trimmed) {
      flush();
      continue;
    }
    // Raw HTML lines (badges, centred logos): left out.
    if (/^<\/?[a-z][^>]*>/i.test(trimmed)) {
      flush();
      continue;
    }
    const h = /^(#{1,6})\s+(.*?)\s*#*$/.exec(trimmed);
    if (h) {
      flush();
      const level = Math.min(3, h[1]?.length ?? 1) as 1 | 2 | 3;
      blocks.push({ t: "h", level, v: inline(h[2] ?? "") });
      continue;
    }
    const next = (lines[i + 1] ?? "").trim();
    if (para.length === 0 && /^(=+|-+)$/.test(next) && next.length >= 3) {
      blocks.push({ t: "h", level: next.startsWith("=") ? 1 : 2, v: inline(trimmed) });
      i++;
      continue;
    }
    if (/^([-*_])(\s*\1){2,}$/.test(trimmed)) {
      flush();
      blocks.push({ t: "rule" });
      continue;
    }
    if (trimmed.startsWith("|")) {
      flush();
      const rows: string[] = [];
      for (; i < lines.length && (lines[i] ?? "").trim().startsWith("|"); i++) rows.push((lines[i] ?? "").trim());
      i--;
      blocks.push({ t: "pre", v: rows.filter((r) => !/^\|[\s:|-]+\|$/.test(r)).join("\n"), plain: false });
      continue;
    }
    const li = /^\s*([-*+]|\d+[.)])\s+(.*)$/.exec(line);
    if (li) {
      flush();
      const ordered = /\d/.test(li[1] ?? "");
      const items: Inline[][] = [];
      for (; i < lines.length; i++) {
        const m = /^\s*([-*+]|\d+[.)])\s+(.*)$/.exec(lines[i] ?? "");
        if (!m) {
          // A wrapped line of the item before.
          const cont = (lines[i] ?? "").trim();
          if (cont && /^\s{2,}/.test(lines[i] ?? "") && items.length) {
            items[items.length - 1]?.push({ t: "text", v: " " }, ...inline(cont));
            continue;
          }
          break;
        }
        items.push(inline((m[2] ?? "").replace(/^\[[ xX]\]\s*/, "")));
      }
      i--;
      blocks.push({ t: "list", ordered, items });
      continue;
    }
    if (trimmed.startsWith(">")) {
      flush();
      blocks.push({ t: "quote", v: inline(trimmed.replace(/^>\s?/, "")) });
      continue;
    }
    if (/^ {4}|\t/.test(line) && para.length === 0) {
      const code: string[] = [];
      for (; i < lines.length && (/^ {4}|\t/.test(lines[i] ?? "") || !(lines[i] ?? "").trim()); i++) code.push((lines[i] ?? "").replace(/^ {4}|\t/, ""));
      i--;
      blocks.push({ t: "pre", v: code.join("\n").trimEnd(), plain: false });
      continue;
    }
    para.push(trimmed);
  }
  flush();
  return blocks;
}

/**
 * Plain-text READMEs: a line underlined with ==== or ---- is a heading, and everything else is
 * kept as written (these files line up columns with spaces), with links made clickable.
 */
export function parsePlain(text: string): Block[] {
  const lines = text.split("\n");
  const blocks: Block[] = [];
  let body: string[] = [];
  const flush = () => {
    const v = body.join("\n").replace(/^\n+|\s+$/g, "");
    if (v) blocks.push({ t: "pre", v, plain: true });
    body = [];
  };
  for (let i = 0; i < lines.length; i++) {
    const line = (lines[i] ?? "").trimEnd();
    const next = (lines[i + 1] ?? "").trim();
    if (line.trim() && /^(=+|-+)$/.test(next) && next.length >= 3) {
      flush();
      blocks.push({ t: "h", level: next.startsWith("=") ? 1 : 2, v: linkify(line.trim()) });
      i++;
      continue;
    }
    body.push(line);
  }
  flush();
  return blocks;
}

export { linkify };
