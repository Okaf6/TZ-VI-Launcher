// Live install, build and mod jobs, fed by the `job` event.
import { onJob } from "$lib/api/events";
import { api } from "$lib/api/commands";
import type { JobEvent, JobStage } from "$lib/types";

export interface JobState {
  stage: JobStage;
  text: string;
  done: number;
  total: number;
  lines: string[];
  finished: boolean;
  ok: boolean;
}

const MAX_LINES = 400;

class Jobs {
  map = $state<Record<string, JobState>>({});
  #listeners: ((e: JobEvent) => void)[] = [];

  get(id: string): JobState | undefined {
    return this.map[id];
  }

  running(id: string): boolean {
    const j = this.map[id];
    return !!j && !j.finished;
  }

  /** Marks a job as started before its first event arrives. */
  begin(id: string, text: string, total = 0) {
    this.map[id] = { stage: "download", text, done: 0, total, lines: [], finished: false, ok: false };
  }

  clear(id: string) {
    delete this.map[id];
  }

  /** Called on every job's end. Returns a function that stops it. */
  onFinish(fn: (e: JobEvent) => void): () => void {
    this.#listeners.push(fn);
    return () => {
      this.#listeners = this.#listeners.filter((f) => f !== fn);
    };
  }

  async start() {
    for (const id of await api.jobsRunning().catch(() => [] as string[])) {
      this.begin(id, "Working…");
    }
    await onJob((e) => {
      const j = this.map[e.id] ?? { stage: "", text: "", done: 0, total: 0, lines: [], finished: false, ok: false };
      j.stage = e.stage;
      j.done = e.done;
      if (e.line !== undefined) {
        j.lines.push(e.line);
        if (j.lines.length > MAX_LINES) j.lines.splice(0, j.lines.length - MAX_LINES);
      } else {
        if (e.text) j.text = e.text;
        j.total = e.total;
      }
      if (e.finished) {
        j.finished = true;
        j.ok = e.ok;
        j.text = e.text;
      }
      this.map[e.id] = j;
      if (e.finished) for (const fn of this.#listeners) fn(e);
    });
  }
}

export const jobs = new Jobs();
