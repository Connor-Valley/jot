<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import AppIcon from "./AppIcon.vue";
import CatFace from "./CatFace.vue";
import ItemDetail from "./ItemDetail.vue";
import {
  api,
  blankItem,
  dateIn,
  dayLabel,
  dueLabel,
  homeView,
  isOnToday,
  sinceLabel,
  timeLabel,
  VIEWS,
  type ClosedAs,
  type Item,
  type ItemEdit,
  type Reschedule,
  type View,
} from "./items";

const view = ref<View>("today");
const items = ref<Item[]>([]);
const counts = ref<Partial<Record<View, number>>>({});
const selected = ref<Item | null>(null);
const error = ref("");
const notice = ref("");
/** The item a shortcut just moved out of the view, so it can be followed. */
const movedItem = ref<Item | null>(null);
const loaded = ref(false);
/** Whether the selected item fills the window, with the sidebar and list hidden. */
const expanded = ref(false);
const detail = ref<InstanceType<typeof ItemDetail>>();

/** The latest new item. Its id is 0 until there's text to save. */
interface NewItem {
  id: number;
  key: string;
  view: View;
}
const newItem = ref<NewItem>({ id: 0, key: "new-0", view: "today" });
/** Whether the open item is blank, so it's only in the editor so far. */
const isBlank = computed(() => selected.value?.id === 0);
/** The page for a new item, on the right whenever nothing is selected. */
const blankPage = ref<Item>(blankItem("today"));
/** Finished items aren't added by hand, so Done has no page for a new one. */
const shown = computed(() => selected.value ?? (view.value === "done" ? null : blankPage.value));
/** Stays the same when a new item gets its id, so typing isn't interrupted. */
const detailKey = computed(() =>
  shown.value?.id === newItem.value.id ? newItem.value.key : shown.value?.id,
);

let newItems = 0;
function resetBlankPage() {
  // Nothing is added to Done, and the digest is mostly about today.
  const target = view.value === "done" ? "inbox" : view.value === "digest" ? "today" : view.value;
  newItem.value = { id: 0, key: `new-${++newItems}`, view: target };
  blankPage.value = blankItem(target);
}
watch(
  [view, selected],
  () => {
    if (!selected.value) resetBlankPage();
  },
  { flush: "sync", immediate: true },
);

/** Clicking into the blank page starts a new item, the same as the New button. */
function startBlank() {
  if (!selected.value && shown.value) selected.value = shown.value;
}

/** The dev version looks the same otherwise, but has its own notes. */
const appName = import.meta.env.DEV ? "Jot (dev)" : "Jot";

const current = computed(() => VIEWS.find((v) => v.id === view.value)!);

const longDate = () =>
  new Date().toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" });

/** What a row says under its title. */
function details(item: Item): { text: string; pastDue?: boolean }[] {
  const parts: { text: string; pastDue?: boolean }[] = [];
  if (item.closedAs === "notPlanned") parts.push({ text: "Not planned" });
  if (item.waiting) parts.push({ text: `Waiting${item.waitingOn ? ` on ${item.waitingOn}` : ""}` });
  if (item.alarmTime && item.showOn! >= dateIn(0)) parts.push({ text: `Alarm ${timeLabel(item.alarmTime)}` });
  if (item.dueOn && item.status === "open") parts.push({ text: dueLabel(item), pastDue: item.pastDue });
  if (view.value === "today" || (view.value === "digest" && isOnToday(item))) {
    const since = sinceLabel(item);
    if (since) parts.push({ text: since });
  } else if (isOnToday(item)) parts.push({ text: "On Today" });
  else if (item.showOn && view.value !== "upcoming") parts.push({ text: dayLabel(item.showOn) });
  return parts;
}

/** Today also lists what was finished today, after these. */
const openItems = computed(() =>
  view.value === "today" ? items.value.filter((i) => i.status === "open") : items.value,
);

const groups = computed(() => {
  if (view.value === "digest") {
    const isToday = (i: Item) => !i.pastDue && isOnToday(i);
    return [
      { label: "Missed due date", items: items.value.filter((i) => i.pastDue) },
      { label: "Today", items: items.value.filter(isToday) },
      { label: "Waiting", items: items.value.filter((i) => !i.pastDue && !isToday(i)) },
    ].filter((group) => group.items.length);
  }
  if (view.value === "today") {
    const crossedOff = items.value.filter((i) => i.status === "done");
    return [
      { label: "", items: openItems.value },
      ...(crossedOff.length ? [{ label: "Completed today", items: crossedOff }] : []),
    ];
  }
  if (view.value !== "upcoming") return [{ label: "", items: items.value }];
  const byDate = new Map<string, Item[]>();
  for (const item of items.value) {
    const date = item.listDay!;
    byDate.set(date, [...(byDate.get(date) ?? []), item]);
  }
  return [...byDate].map(([date, items]) => ({ label: dayLabel(date), items }));
});

// Calls run one at a time so saves reach the database in the order they were made.
let queue = Promise.resolve();
function run(work: () => Promise<void>) {
  queue = queue.then(async () => {
    try {
      await work();
      error.value = "";
    } catch (e) {
      error.value = String(e);
    }
  });
}

async function load() {
  const target = view.value;
  const [list, totals] = await Promise.all([api.list(target), api.counts()]);
  counts.value = totals;
  if (target !== view.value) return;
  items.value = list;
  loaded.value = true;
}

const refresh = () => run(load);

function show(next: View) {
  if (next === view.value) return;
  view.value = next;
  items.value = [];
  loaded.value = false;
  selected.value = null;
  movedItem.value = null;
  refresh();
}

/** Switches to the view an item is in now, keeping it selected and its editor open. */
async function follow(item: Item) {
  view.value = homeView(item);
  items.value = [];
  loaded.value = false;
  movedItem.value = null;
  await load();
  await select(items.value.find((i) => i.id === item.id));
}

async function addNew() {
  if (!isBlank.value) {
    movedItem.value = null;
    selected.value = null;
    resetBlankPage();
    show(newItem.value.view);
    selected.value = blankPage.value;
    await nextTick();
    document.querySelector("li.selected")?.scrollIntoView({ block: "nearest" });
  }
  detail.value?.focusTitle();
}

/** Saves a new item. It's in the database only while it has text, so a blank one leaves nothing. */
async function saveNew(item: NewItem, edit: ItemEdit): Promise<Item | null> {
  const setId = (id: number) => {
    const open = selected.value?.id === item.id && newItem.value.key === item.key;
    item.id = id;
    // Changed in place, so the editor keeps what's being typed.
    if (open) selected.value!.id = id;
  };
  if (!edit.title) {
    if (item.id) await api.remove(item.id);
    setId(0);
    return null;
  }
  if (!item.id) setId((await api.create(edit.title, item.view)).id);
  return api.update(item.id, edit);
}

let latestSave = 0;
function save(id: number, edit: ItemEdit, moved: boolean) {
  const thisSave = ++latestSave;
  const from = view.value;
  const added = id === newItem.value.id ? newItem.value : null;
  run(async () => {
    const before = added?.id;
    const item = added ? await saveNew(added, edit) : await api.update(id, edit);
    if (!item) {
      if (before) await load();
      return;
    }
    if (added) {
      id = item.id;
      moved ||= !before;
    }
    // A newer edit is already queued, so don't put older values back in the editor.
    if (thisSave === latestSave && selected.value?.id === id) selected.value = item;
    if (moved) {
      await load();
      explainStaying(item);
      const left = !items.value.some((i) => i.id === id);
      if (left && view.value === from && selected.value?.id === id) await follow(item);
    } else items.value = items.value.map((i) => (i.id === id ? item : i));
  });
}

function close(id: number, closedAs: ClosedAs | null) {
  run(async () => {
    const item = await api.close(id, closedAs);
    if (selected.value?.id === id) selected.value = item;
    await load();
  });
}

function remove(id: number) {
  run(async () => {
    await api.remove(id);
    if (selected.value?.id === id) selected.value = null;
    await load();
  });
}

// Where the selection is in the list, kept when the selected item leaves it.
let position = 0;
watch([selected, items], () => {
  const index = items.value.findIndex((i) => i.id === selected.value?.id);
  if (index >= 0) position = index;
});

watch(selected, (item) => {
  if (!item) expanded.value = false;
});

async function setExpanded(on: boolean) {
  expanded.value = on && !!selected.value;
  await nextTick();
  document.querySelector("li.selected")?.scrollIntoView({ block: "nearest" });
}

async function select(item: Item | undefined) {
  if (!item) return;
  selected.value = item;
  await nextTick();
  document.querySelector("li.selected")?.scrollIntoView({ block: "nearest" });
}

function step(by: 1 | -1) {
  const list = items.value;
  const listed = list.some((i) => i.id === selected.value?.id);
  // If the selected item has left the list, the next one is now in its place.
  const next = !selected.value ? 0 : listed || by < 0 ? position + by : position;
  select(list[Math.max(0, Math.min(next, list.length - 1))]);
}

/** A due date keeps an item on Today, so putting it off seems to do nothing. */
function explainStaying(item: Item) {
  if (!isOnToday(item) || !item.dueOn || item.dueOn > dateIn(0)) return;
  const putOff = item.later || (item.showOn ? item.showOn > dateIn(0) : item.waiting);
  if (!putOff) return;
  notice.value = `“${item.title}” stays on Today because of its due date.`;
}

/** Moves an item on Today, and shows it there before it's saved. */
function moveTo(item: Item, index: number) {
  const others = openItems.value.filter((i) => i.id !== item.id);
  if (openItems.value[index]?.id === item.id) return;
  const before = others[index]?.id ?? null;
  others.splice(index, 0, item);
  items.value = [...others, ...items.value.filter((i) => i.status === "done")];
  run(async () => {
    try {
      await api.moveToday(item.id, before);
    } finally {
      await load();
    }
  });
}

/** Set while an item on Today is dragged. `to` is its new place among the others. */
const drag = ref<{ item: Item; to: number; lineY: number } | null>(null);
/** A drag ends with a click on the item, which shouldn't also open it. */
let justDragged = false;

function startDrag(e: PointerEvent, item: Item) {
  if (view.value !== "today" || item.status === "done" || e.button !== 0) return;
  if ((e.target as HTMLElement).matches("input")) return;
  const row = e.currentTarget as HTMLElement;
  const list = row.parentElement!;
  const scroller = list.closest<HTMLElement>(".list")!;
  const startY = e.clientY;

  const move = (e: PointerEvent) => {
    // A few pixels are just an unsteady click.
    if (!drag.value && Math.abs(e.clientY - startY) < 5) return;
    const edges = scroller.getBoundingClientRect();
    if (e.clientY < edges.top + 24) scroller.scrollTop -= 8;
    else if (e.clientY > edges.bottom - 24) scroller.scrollTop += 8;

    const others = [...list.children].filter((el) => el !== row) as HTMLElement[];
    const middle = (el: HTMLElement) => {
      const box = el.getBoundingClientRect();
      return box.top + box.height / 2;
    };
    const below = others.findIndex((el) => e.clientY < middle(el));
    const to = below < 0 ? others.length : below;
    const last = others[others.length - 1];
    const lineY = others[to]?.offsetTop ?? (last ? last.offsetTop + last.offsetHeight : 0);
    drag.value = { item, to, lineY };
  };
  const stop = (e: Event) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", stop);
    window.removeEventListener("pointercancel", stop);
    window.removeEventListener("blur", stop);
    window.removeEventListener("keydown", cancel, true);
    const dropped = drag.value;
    drag.value = null;
    if (!dropped) return;
    justDragged = true;
    // The click, if there is one, comes right after this.
    setTimeout(() => (justDragged = false));
    if (e.type === "pointerup") moveTo(dropped.item, dropped.to);
  };
  const cancel = (e: KeyboardEvent) => {
    if (e.key !== "Escape" || !drag.value) return;
    e.stopPropagation();
    stop(e);
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", stop);
  window.addEventListener("pointercancel", stop);
  window.addEventListener("blur", stop);
  window.addEventListener("keydown", cancel, true);
}

function pick(item: Item) {
  if (!justDragged) selected.value = item;
}

/** Runs a shortcut on an item. If that takes it out of the view, the next item is selected. */
function change(id: number, work: () => Promise<Item>) {
  run(async () => {
    const wasListed = items.value.some((i) => i.id === id);
    const place = position;
    const item = await work();
    if (selected.value?.id === id) selected.value = item;
    await load();
    explainStaying(item);
    if (selected.value?.id !== id) return;
    const listed = items.value.some((i) => i.id === id);
    const crossedOff = listed && view.value === "today" && item.status === "done";
    if (!wasListed || (listed && !crossedOff)) return;
    // An expanded item stays open rather than turning into the next one.
    if (!expanded.value) {
      const left = openItems.value;
      selected.value = left[Math.min(place, left.length - 1)] ?? null;
    }
    // Crossed off, it's still in sight.
    if (!crossedOff) movedItem.value = item;
  });
}

function showMoved() {
  const item = movedItem.value;
  if (item) run(() => follow(item));
}

function toggleWaiting(item: Item) {
  if (item.waiting) return change(item.id, () => api.reschedule(item.id, "toggleWaiting"));
  // Stays selected, to say what it's waiting on.
  run(async () => {
    const wasListed = items.value.some((i) => i.id === item.id);
    const updated = await api.reschedule(item.id, "toggleWaiting");
    const stillSelected = selected.value?.id === item.id;
    if (stillSelected) selected.value = updated;
    await load();
    explainStaying(updated);
    if (wasListed && !items.value.some((i) => i.id === item.id)) movedItem.value = updated;
    if (stillSelected) await detail.value?.editWaitingOn();
  });
}

const RESCHEDULE_KEYS: Record<string, Reschedule> = { t: "today", m: "tomorrow", l: "later" };

function onKeydown(e: KeyboardEvent) {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.repeat && !e.key.startsWith("Arrow")) return;
  const target = e.target as HTMLElement;
  const typing =
    target.isContentEditable || target.matches("textarea, select, input:not([type=checkbox])");
  const item = selected.value;

  if (e.key === "Enter" && e.metaKey) {
    if (!item?.id || item.kind === "note") return;
    e.preventDefault();
    change(item.id, () => api.close(item.id, item.status === "open" ? "completed" : null));
    return;
  }
  if (e.metaKey && !e.shiftKey && !e.ctrlKey && !e.altKey && e.key.toLowerCase() === "n") {
    e.preventDefault();
    addNew();
    return;
  }
  if (e.metaKey && e.shiftKey && !e.ctrlKey && !e.altKey && e.key.toLowerCase() === "f") {
    e.preventDefault();
    setExpanded(!expanded.value);
    return;
  }
  if (e.altKey && !e.metaKey && !e.ctrlKey && !typing && !expanded.value) {
    const by = { ArrowUp: -1, ArrowDown: 1 }[e.key];
    const index = openItems.value.findIndex((i) => i.id === item?.id);
    if (!by || view.value !== "today" || !item || index < 0) return;
    e.preventDefault();
    if (openItems.value[index + by]) moveTo(item, index + by);
    return;
  }
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  if (e.key === "Escape" && isBlank.value) {
    selected.value = null;
    return;
  }
  if (typing) {
    // Leaves the field, so the single-key shortcuts work again.
    if (e.key === "Escape") target.blur();
    return;
  }
  if (expanded.value) {
    if (e.key === "Escape") return void setExpanded(false);
    // The list is out of sight, so the arrows only scroll.
    if (e.key.startsWith("Arrow")) return;
  }
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    step(e.key === "ArrowDown" ? 1 : -1);
    return;
  }
  if (!item?.id || item.status === "done") return;

  const key = e.key.toLowerCase();
  if (key in RESCHEDULE_KEYS) change(item.id, () => api.reschedule(item.id, RESCHEDULE_KEYS[key]));
  else if (key === "w") toggleWaiting(item);
  else if (key === "x" && item.kind === "task") change(item.id, () => api.close(item.id, "notPlanned"));
  else if (key === "d") detail.value?.pickDate();
  else return;
  e.preventDefault();
}

function showDigest() {
  show("digest");
  // Jot may come forward while someone types elsewhere, so stray keys must not change anything.
  selected.value = null;
  (document.activeElement as HTMLElement | null)?.blur();
  refresh();
}

function showAlarm(itemId: number | null) {
  expanded.value = false;
  show("today");
  notice.value = "";
  run(async () => {
    await load();
    await select(items.value.find((i) => i.id === itemId));
  });
}

// Coming back to the window the next morning should show the new day.
let listeners: Promise<UnlistenFn>[] = [];
let dayTimer = 0;
onMounted(() => {
  refresh();
  // So should a window that was left in front overnight.
  let day = dateIn(0);
  dayTimer = window.setInterval(() => {
    if (day === dateIn(0)) return;
    day = dateIn(0);
    if (!selected.value) resetBlankPage();
    refresh();
  }, 30_000);
  window.addEventListener("focus", refresh);
  window.addEventListener("keydown", onKeydown);
  listeners = [
    // Sent when quick capture saves an item.
    listen("items-changed", refresh),
    listen("show-digest", showDigest),
    listen<number | null>("alarm-clicked", (e) => showAlarm(e.payload)),
    listen<string[]>("alarms-rang", (e) => {
      notice.value = `Alarm: ${e.payload.join(", ")}`;
    }),
  ];
});
onUnmounted(() => {
  window.clearInterval(dayTimer);
  window.removeEventListener("focus", refresh);
  window.removeEventListener("keydown", onKeydown);
  for (const listener of listeners) listener.then((stop) => stop());
});
</script>

<template>
  <div class="app" :class="{ expanded }">
    <!-- The window has no title bar of its own, so its edges move it. -->
    <div class="drag-strip" data-tauri-drag-region />
    <nav aria-label="Views" data-tauri-drag-region="deep">
      <p class="app-name">{{ appName }}</p>
      <button
        v-for="v in VIEWS"
        :key="v.id"
        type="button"
        :aria-current="v.id === view ? 'page' : undefined"
        @click="show(v.id)"
      >
        <AppIcon :name="v.id" />
        <span class="grow">{{ v.label }}</span>
        <span v-if="counts[v.id] && v.id !== 'done'" class="count">{{ counts[v.id] }}</span>
      </button>
      <CatFace class="cat" />
    </nav>

    <main>
      <div class="heading" data-tauri-drag-region="deep">
        <div>
          <h1>{{ current.label }}</h1>
          <p v-if="view === 'digest' || view === 'today'" class="date">{{ longDate() }}</p>
        </div>
        <button type="button" class="new" title="New item (⌘N)" @click="addNew">
          <AppIcon name="plus" :size="18" :weight="3" /> New
        </button>
      </div>
      <p v-if="notice" class="notice" role="status">
        <span>{{ notice }}</span> <button type="button" @click="notice = ''">Dismiss</button>
      </p>
      <p v-if="movedItem" class="notice" role="status">
        <span>
          “{{ movedItem.title }}” moved to {{ VIEWS.find((v) => v.id === homeView(movedItem!))!.label }}.
        </span>
        <button type="button" @click="showMoved">Show</button>
      </p>
      <p v-if="error" class="notice error" role="alert">{{ error }}</p>

      <div class="list">
        <p v-if="loaded && !openItems.length && !isBlank" class="empty">{{ current.empty }}</p>
        <!-- Where the new item will be: last on Today, first elsewhere. -->
        <ul v-if="isBlank && view !== 'today'">
          <li class="selected blank">New item</li>
        </ul>
        <section v-for="group in groups" :key="group.label">
          <h2 v-if="group.label">{{ group.label }}</h2>
          <ul>
            <li
              v-for="item in group.items"
              :key="item.id"
              :class="{
                selected: item.id === selected?.id,
                'crossed-off': view === 'today' && item.status === 'done',
                'not-planned': item.closedAs === 'notPlanned',
                dragging: item.id === drag?.item.id,
              }"
              @pointerdown="startDrag($event, item)"
            >
              <input
                v-if="item.kind === 'task'"
                type="checkbox"
                :checked="item.status === 'done'"
                :aria-label="`Complete ${item.title}`"
                @change="close(item.id, ($event.target as HTMLInputElement).checked ? 'completed' : null)"
              />
              <AppIcon v-else name="notes" :size="20" class="note-mark" />
              <button type="button" @click="pick(item)">
                <span class="item-title">{{ item.title }}</span>
                <span v-if="details(item).length" class="meta">
                  <template v-for="(part, i) in details(item)" :key="part.text">
                    <template v-if="i"> · </template>
                    <span :class="{ 'past-due': part.pastDue }">{{ part.text }}</span>
                  </template>
                </span>
              </button>
            </li>
            <li
              v-if="drag && !group.label"
              class="drop-line"
              aria-hidden="true"
              :style="{ top: `${drag.lineY}px` }"
            />
          </ul>
          <ul v-if="isBlank && view === 'today' && !group.label">
            <li class="selected blank">New item</li>
          </ul>
        </section>
        <button
          v-if="view === 'digest' && counts.inbox"
          type="button"
          class="inbox-link"
          @click="show('inbox')"
        >
          <AppIcon name="inbox" />
          {{ counts.inbox }} {{ counts.inbox === 1 ? "item" : "items" }} in Inbox without a date
        </button>
      </div>
    </main>

    <ItemDetail
      v-if="shown"
      ref="detail"
      :key="detailKey"
      :item="shown"
      :expanded="expanded"
      @focusin="startBlank"
      @save="(edit, moved) => save(shown!.id, edit, moved)"
      @close="(closedAs) => close(shown!.id, closedAs)"
      @remove="remove(shown!.id)"
      @toggle-expanded="setExpanded(!expanded)"
    />
    <p v-else class="detail empty">Pick an item to see its notes.</p>
  </div>
</template>
