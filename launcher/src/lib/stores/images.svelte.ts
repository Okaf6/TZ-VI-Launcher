import { SvelteMap } from "svelte/reactivity";
import { api } from "$lib/api/commands";
import { portwatch } from "$lib/stores/portwatch.svelte";
import type { Effort } from "$lib/types";

/**
 * The picture PortWatch shows for a build, the same way its site picks it: the effort's own
 * image when it has one, else the repository owner's avatar. Returns the key the launcher
 * fetches by, or null.
 */
export function imageKey(repo: string | null | undefined, effort?: Effort | null): string | null {
  if (effort?.avatar && /^assets\/img\/[\w/.-]+$/.test(effort.avatar)) return effort.avatar;
  const r = repo ?? effort?.repo ?? "";
  if (/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(r)) return r;
  if (/^[a-z0-9-]+(?:\.[a-z0-9-]+)+\/[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/i.test(r)) return r;
  return null;
}

/** Pictures as `data:` URLs, fetched once per key by the Rust side and cached on disk. */
class ImageStore {
  #urls = new SvelteMap<string, string | null>();
  #asked = new Set<string>();

  /** The picture for a key: undefined while it loads, null when there is none. */
  get(key: string | null): string | null | undefined {
    if (!key) return null;
    if (!this.#asked.has(key)) {
      this.#asked.add(key);
      void api
        .image(key)
        .then((u) => this.#urls.set(key, u))
        .catch(() => this.#urls.set(key, null));
    }
    return this.#urls.get(key);
  }
}

export const images = new ImageStore();

/** The picture key for an installed build: its PortWatch effort's picture, else its owner's. */
export function installArt(id: string, repo: string): string | null {
  return imageKey(repo, portwatch.forInstall(id, repo)?.effort);
}

/** The picture key for a project page such as `https://github.com/owner/name`. */
export function pageArt(page: string): string | null {
  const m = /^https:\/\/(?:github\.com\/)?([^?#]+?)\/?$/.exec(page);
  return m ? imageKey(m[1]) : null;
}
