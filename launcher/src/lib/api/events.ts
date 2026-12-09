// The events the Rust side sends.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { JobEvent } from "$lib/types";

/** Install, build and mod jobs: progress, cargo lines, and the end. */
export function onJob(handler: (event: JobEvent) => void): Promise<UnlistenFn> {
  return listen<JobEvent>("job", (e) => handler(e.payload));
}

/** A build started (its id) or ended (null). */
export function onRun(handler: (id: string | null) => void): Promise<UnlistenFn> {
  return listen<string | null>("run", (e) => handler(e.payload));
}
