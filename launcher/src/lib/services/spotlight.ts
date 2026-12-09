/**
 * The pointer's light on cards. One listener for the whole window: it finds the card under
 * the pointer (`.panel`, `.spot`) and tells it where the pointer is (--mx/--my), at most once
 * a frame. The card's CSS draws the light; nothing here touches layout.
 */
export function startSpotlight(): () => void {
  let frame = 0;
  let last: PointerEvent | null = null;

  function paint() {
    frame = 0;
    const e = last;
    if (!e || document.documentElement.classList.contains("playing")) return;
    const card = (e.target as Element | null)?.closest?.<HTMLElement>(".panel, .spot, .stat-tile");
    if (!card) return;
    const r = card.getBoundingClientRect();
    card.style.setProperty("--mx", `${e.clientX - r.left}px`);
    card.style.setProperty("--my", `${e.clientY - r.top}px`);
  }

  function move(e: PointerEvent) {
    last = e;
    if (!frame) frame = requestAnimationFrame(paint);
  }

  document.addEventListener("pointermove", move, { passive: true });
  return () => {
    document.removeEventListener("pointermove", move);
    if (frame) cancelAnimationFrame(frame);
  };
}
