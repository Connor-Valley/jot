import { computed, onMounted, onUnmounted, reactive, ref, watch } from "vue";

/** The dividers: right of the sidebar, and left of the open item. */
export type Divider = "sidebar" | "detail";

const SIDEBAR = { usual: 216, min: 160, max: 320 };
const LIST_MIN = 290;
const DETAIL_MIN = 340;
/** How much of the space beside the sidebar the open item gets. */
const USUAL_SHARE = 0.54;
const KEY = "columns";

const clamp = (n: number, min: number, max: number) => Math.max(min, Math.min(n, max));

/** The widths of the main window's columns, which are kept for the next launch. */
export function useColumns() {
  const wanted = reactive({ sidebar: SIDEBAR.usual, share: USUAL_SHARE });
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    if (Number.isFinite(saved.sidebar)) wanted.sidebar = saved.sidebar;
    if (Number.isFinite(saved.share)) wanted.share = saved.share;
  } catch {
    // Not worth more than starting over with the usual widths.
  }
  watch(wanted, () => localStorage.setItem(KEY, JSON.stringify(wanted)));

  const total = ref(window.innerWidth);
  const measure = () => (total.value = window.innerWidth);
  onMounted(() => window.addEventListener("resize", measure));
  onUnmounted(() => window.removeEventListener("resize", measure));

  const sidebarMax = () => Math.min(SIDEBAR.max, total.value - LIST_MIN - DETAIL_MIN);
  // In a small window they give way, without forgetting what was wanted.
  const sidebar = computed(() => clamp(wanted.sidebar, SIDEBAR.min, sidebarMax()));
  const detail = computed(() => {
    const space = total.value - sidebar.value;
    return clamp(Math.round(space * wanted.share), DETAIL_MIN, space - LIST_MIN);
  });
  const style = computed(() => ({
    "--sidebar": `${sidebar.value}px`,
    "--detail": `${detail.value}px`,
  }));

  /** Puts a divider at a distance from the window's left edge, as far as it can go. */
  function moveTo(divider: Divider, x: number) {
    if (divider === "sidebar") {
      // The list makes room for it, until that is as narrow as it gets.
      const keep = detail.value;
      wanted.sidebar = clamp(x, SIDEBAR.min, sidebarMax());
      const space = total.value - sidebar.value;
      wanted.share = clamp(keep, DETAIL_MIN, space - LIST_MIN) / space;
    } else {
      const space = total.value - sidebar.value;
      wanted.share = clamp(total.value - x, DETAIL_MIN, space - LIST_MIN) / space;
    }
  }

  const place = (divider: Divider) =>
    divider === "sidebar" ? sidebar.value : total.value - detail.value;

  function drag(divider: Divider, e: PointerEvent) {
    if (e.button !== 0) return;
    const handle = e.currentTarget as HTMLElement;
    // Keeps the pointer where it was on the divider.
    const offset = place(divider) - e.clientX;
    const move = (e: PointerEvent) => moveTo(divider, e.clientX + offset);
    handle.setPointerCapture(e.pointerId);
    handle.addEventListener("pointermove", move);
    handle.addEventListener("lostpointercapture", () => handle.removeEventListener("pointermove", move), {
      once: true,
    });
  }

  function reset(divider: Divider) {
    if (divider === "sidebar") moveTo("sidebar", SIDEBAR.usual);
    else wanted.share = USUAL_SHARE;
  }

  return { style, place, moveTo, drag, reset };
}
