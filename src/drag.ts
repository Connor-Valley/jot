/** A row being dragged: its new place among the others, and where to draw the line for it. */
export interface RowDrag {
  to: number;
  lineY: number;
}

/**
 * Follows a pointer that went down on a row of a list, until it's dropped or cancelled.
 * `onDrag` gets null at the end, and `onDrop` comes after that. `rows` are the rows it
 * can be placed among, if some in the list have a fixed place.
 */
export function dragRow(
  e: PointerEvent,
  handlers: { onDrag: (drag: RowDrag | null) => void; onDrop: (to: number) => void },
  rows = "li",
) {
  const row = (e.currentTarget as HTMLElement).closest("li")!;
  const list = row.parentElement!;
  // The settings scroll as a whole page.
  const scroller = list.closest<HTMLElement>(".list, main")!;
  const startY = e.clientY;
  let drag: RowDrag | null = null;

  const move = (e: PointerEvent) => {
    // A few pixels are just an unsteady click.
    if (!drag && Math.abs(e.clientY - startY) < 5) return;
    const edges = scroller.getBoundingClientRect();
    if (e.clientY < edges.top + 24) scroller.scrollTop -= 8;
    else if (e.clientY > edges.bottom - 24) scroller.scrollTop += 8;

    const others = [...list.children].filter((el) => el !== row && el.matches(rows)) as HTMLElement[];
    const middle = (el: HTMLElement) => {
      const box = el.getBoundingClientRect();
      return box.top + box.height / 2;
    };
    const below = others.findIndex((el) => e.clientY < middle(el));
    const to = below < 0 ? others.length : below;
    const last = others[others.length - 1];
    const lineY = others[to]?.offsetTop ?? (last ? last.offsetTop + last.offsetHeight : 0);
    drag = { to, lineY };
    handlers.onDrag(drag);
  };
  const stop = (e: Event) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", stop);
    window.removeEventListener("pointercancel", stop);
    window.removeEventListener("blur", stop);
    window.removeEventListener("keydown", cancel, true);
    const dropped = drag;
    drag = null;
    if (!dropped) return;
    handlers.onDrag(null);
    if (e.type === "pointerup") handlers.onDrop(dropped.to);
  };
  const cancel = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || !drag) return;
    e.stopPropagation();
    stop(e);
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", stop);
  window.addEventListener("pointercancel", stop);
  window.addEventListener("blur", stop);
  window.addEventListener("keydown", cancel, true);
}
