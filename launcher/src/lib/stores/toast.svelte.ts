export type ToastTone = "info" | "ok" | "bad";

export interface ToastItem {
  id: number;
  text: string;
  tone: ToastTone;
}

class Toasts {
  items = $state<ToastItem[]>([]);
  #next = 1;

  show(text: string, tone: ToastTone = "info") {
    const id = this.#next++;
    this.items = [...this.items, { id, text, tone }].slice(-4);
    window.setTimeout(() => this.dismiss(id), tone === "bad" ? 9000 : 4500);
  }

  dismiss(id: number) {
    this.items = this.items.filter((t) => t.id !== id);
  }
}

export const toasts = new Toasts();
