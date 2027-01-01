<script setup lang="ts">
import { openUrl } from "@tauri-apps/plugin-opener";
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import AppIcon, { type IconName } from "./AppIcon.vue";
import CatFace from "./CatFace.vue";
import { useColumns } from "./columns";
import { dropCursor } from "./cursor";
import { dragRow, type RowDrag } from "./drag";
import ItemDetail from "./ItemDetail.vue";
import PopMenu, { type MenuItem } from "./PopMenu.vue";
import ProfileSettings from "./ProfileSettings.vue";
import {
  api,
  blankItem,
  closedLabel,
  dateIn,
  dayLabel,
  dueLabel,
  emptyText,
  homeView,
  isCrossedOff,
  isOnToday,
  listIdOf,
  listView,
  nameOf,
  prSinceLabel,
  showColor,
  sinceLabel,
  timeLabel,
  usualName,
  webAddress,
  type ClosedAs,
  type Item,
  type ItemEdit,
  type NewVersion,
  type Profile,
  type PrStep,
  type Reschedule,
  type SidebarEntry,
  type View,
} from "./items";
import SidebarSettings from "./SidebarSettings.vue";
import UpdateDialog from "./UpdateDialog.vue";
import UpdateSettings from "./UpdateSettings.vue";

const view = ref<View>("today");
const items = ref<Item[]>([]);
/** Everything the sidebar can show, in order. */
const entries = ref<SidebarEntry[]>([]);
const profiles = ref<Profile[]>([]);
/** The one everything here is about. */
const profile = computed(() => profiles.value.find((p) => p.open));
const otherProfiles = computed(() => profiles.value.filter((p) => !p.open));
/** With only one, Jot looks the way it would without profiles. */
const hasProfiles = computed(() => profiles.value.length > 1);
const switching = ref(false);
const profileSettings = ref<InstanceType<typeof ProfileSettings>>();
const selected = ref<Item | null>(null);
const error = ref("");
const notice = ref("");
/** The item a shortcut just moved out of the view, so it can be followed. */
const movedItem = ref<Item | null>(null);
const loaded = ref(false);
/** Whether the selected item fills the window, with the sidebar and list hidden. */
const expanded = ref(false);
const detail = ref<InstanceType<typeof ItemDetail>>();
/** Whether the settings are in place of the list. */
const settingsOpen = ref(false);
/** The name being typed for a new list, or null while there isn't one. */
const newList = ref<string | null>(null);
const newListInput = ref<HTMLInputElement>();
const columns = useColumns();
/** Whether "Completed today" is unfolded, which is kept for the next launch. */
const completedShown = ref(localStorage.getItem("completedShown") === "true");
watch(completedShown, (on) => localStorage.setItem("completedShown", String(on)));
const { collapsed } = columns;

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
/** Items get to these from somewhere else, so they have no page for a new one. */
const isForMovedItems = (view: View) => view === "done" || view === "review";
const shown = computed(
  () => selected.value ?? (isForMovedItems(view.value) || settingsOpen.value ? null : blankPage.value),
);
/** Stays the same when a new item gets its id, so typing isn't interrupted. */
const detailKey = computed(() =>
  shown.value?.id === newItem.value.id ? newItem.value.key : shown.value?.id,
);

let newItems = 0;
function resetBlankPage() {
  // The digest is mostly about today.
  const target = isForMovedItems(view.value) ? "inbox" : view.value === "digest" ? "today" : view.value;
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
const isDev = import.meta.env.DEV;

const entryOf = (view: View) => entries.value.find((e) => e.view === view);
const viewName = (view: View) => {
  const entry = entryOf(view);
  return entry ? nameOf(entry) : usualName(view);
};
const isList = (entry: SidebarEntry) => listIdOf(entry.view) !== null;
/** A hidden view is in the sidebar too while it's open, such as after following an item there. */
const inSidebar = computed(() => entries.value.filter((e) => e.shown || e.view === view.value));
const lists = computed(() =>
  entries.value.filter(isList).map((e) => ({ id: listIdOf(e.view)!, name: nameOf(e), shown: e.shown })),
);
/** In review is only there with PR tracking on. */
const prTracking = computed(() => !!entryOf("review"));
const inboxCount = computed(() => entryOf("inbox")?.count ?? 0);

const longDate = () =>
  new Date().toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" });

const title = computed(() => {
  if (settingsOpen.value) return "Settings";
  return view.value === "digest" ? greeting() : viewName(view.value);
});

function greeting() {
  const hour = new Date().getHours();
  return hour < 12 ? "Good morning" : hour < 18 ? "Good afternoon" : "Good evening";
}

/** Whether a row ends with the PR icon. In review ones start with it. */
function hasPrMark(item: Item): boolean {
  if (!prTracking.value || item.status === "done") return false;
  return item.prState === "changesRequested" || (item.inReview && view.value === "today");
}

const prTip = (item: Item) => (webAddress(item.prLink ?? "") ? "Open PR" : "Add the PR's link");

/** What a row says under its title. */
function details(item: Item): { text: string; pastDue?: boolean }[] {
  const parts: { text: string; pastDue?: boolean }[] = [];
  if (item.inReview) {
    parts.push({ text: view.value === "today" ? "PR open" : prSinceLabel(item) });
    if (item.listId) parts.push({ text: viewName(listView(item.listId)) });
    return parts;
  }
  if (prTracking.value && item.prState === "changesRequested") parts.push({ text: "Changes requested" });
  if (item.status === "done") {
    // On Today they're under "Completed today", so only the other ways need a word.
    if (view.value !== "today") parts.push({ text: closedLabel(item, prTracking.value) });
    else if (item.closedAs === "notPlanned") parts.push({ text: "Not planned" });
    else if (prTracking.value && item.prState === "merged") parts.push({ text: "PR merged" });
  }
  if (item.waiting && item.status === "open") parts.push({ text: `Waiting${item.waitingOn ? ` on ${item.waitingOn}` : ""}` });
  if (item.alarmTime && item.showOn! >= dateIn(0)) parts.push({ text: `Alarm ${timeLabel(item.alarmTime)}` });
  if (item.dueOn && item.status === "open") parts.push({ text: dueLabel(item), pastDue: item.pastDue });
  if (view.value === "today" || (view.value === "digest" && isOnToday(item))) {
    const since = sinceLabel(item);
    if (since) parts.push({ text: since });
  } else if (isOnToday(item)) parts.push({ text: "On Today" });
  else if (item.showOn && item.status === "open" && view.value !== "later") parts.push({ text: dayLabel(item.showOn) });
  if (item.listId && view.value !== listView(item.listId)) {
    parts.push({ text: viewName(listView(item.listId)) });
  }
  return parts;
}

/** The items the arrow keys go through. */
const listed = computed(() =>
  view.value === "today" && !completedShown.value ? openItems.value : items.value,
);

/** Today also lists what was finished today, after these. */
const openItems = computed(() =>
  view.value === "today" ? items.value.filter((i) => !isCrossedOff(i)) : items.value,
);

const groups = computed(() => {
  if (view.value === "digest") {
    const isToday = (i: Item) => !i.pastDue && isOnToday(i);
    return [
      { label: "Missed due date", items: items.value.filter((i) => i.pastDue) },
      { label: "Today", items: items.value.filter(isToday) },
      { label: viewName("review"), items: items.value.filter((i) => i.inReview) },
      { label: viewName("waiting"), items: items.value.filter((i) => !i.pastDue && !i.inReview && !isToday(i)) },
    ].filter((group) => group.items.length);
  }
  if (view.value === "today") {
    const crossedOff = items.value.filter(isCrossedOff);
    return [
      { label: "", items: openItems.value },
      ...(crossedOff.length ? [{ label: "Completed today", items: crossedOff }] : []),
    ];
  }
  if (view.value !== "later") return [{ label: "", items: items.value }];
  const byDate = new Map<string, Item[]>();
  const undated: Item[] = [];
  for (const item of items.value) {
    if (!item.listDay) undated.push(item);
    else byDate.set(item.listDay, [...(byDate.get(item.listDay) ?? []), item]);
  }
  const days = [...byDate].map(([date, items]) => ({ label: dayLabel(date), items }));
  // A new item has no date yet either.
  if (undated.length || isBlank.value) days.push({ label: days.length ? "No date" : "", items: undated });
  return days;
});
/** Where the new item will be: last on Today, first in Later's undated ones, on top elsewhere. */
const blankPlace = computed(() => {
  if (!isBlank.value) return null;
  return view.value === "today" || view.value === "later" ? view.value : "top";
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
  const [list, sidebar, all] = await Promise.all([api.list(target), api.sidebar(), api.profiles()]);
  entries.value = sidebar;
  profiles.value = all;
  if (profile.value) showColor(profile.value.color);
  if (target !== view.value) return;
  items.value = list;
  loaded.value = true;
}

const refresh = () => run(load);

function show(next: View) {
  settingsOpen.value = false;
  if (next === view.value) return;
  view.value = next;
  items.value = [];
  loaded.value = false;
  selected.value = null;
  movedItem.value = null;
  refresh();
}

/** Leaves everything that's about the open profile behind, for its Today or another's. */
function clearView() {
  view.value = "today";
  items.value = [];
  loaded.value = false;
  selected.value = null;
  movedItem.value = null;
  newList.value = null;
  notice.value = "";
}

function openProfile(id: number) {
  if (id === profile.value?.id) return;
  clearView();
  run(async () => {
    await api.openProfile(id);
    await load();
  });
}

/** Makes a profile and opens it. Resolves to whether that worked. */
function createProfile(name: string) {
  return new Promise<boolean>((resolve) => {
    run(async () => {
      try {
        await api.openProfile(await api.createProfile(name));
        settingsOpen.value = false;
        clearView();
        await load();
        resolve(true);
      } finally {
        resolve(false);
      }
    });
  });
}

async function startNewProfile() {
  if (!settingsOpen.value) toggleSettings();
  await nextTick();
  await profileSettings.value?.startNew();
}

const profileMenu = computed<MenuItem[][]>(() => [
  profiles.value.map((p) => ({ label: p.name, color: p.color, checked: p.open, run: () => openProfile(p.id) })),
  [{ label: "New profile…", run: startNewProfile }],
]);

/** Moves an item to another profile. The next item is selected in its place. */
function moveToProfile(item: Item, id: number) {
  run(async () => {
    const place = items.value.findIndex((i) => i.id === item.id);
    const moved = await api.setProfile(item.id, id);
    const wasOpen = selected.value?.id === item.id;
    if (wasOpen) selected.value = null;
    await load();
    const left = items.value;
    if (wasOpen && !selected.value && place >= 0) await select(left[Math.min(place, left.length - 1)]);
    movedItem.value = moved;
  });
}

/** Where an item that just left the view is now. */
function placeOf(item: Item) {
  const other = otherProfiles.value.find((p) => p.id === item.profileId);
  return other ? other.name : viewName(homeView(item));
}

/** Switches to the view an item is in now, keeping it selected and its editor open. */
async function follow(item: Item) {
  if (item.profileId !== profile.value?.id) {
    clearView();
    await api.openProfile(item.profileId);
  }
  settingsOpen.value = false;
  view.value = homeView(item);
  items.value = [];
  loaded.value = false;
  movedItem.value = null;
  await load();
  await select(items.value.find((i) => i.id === item.id));
}

function toggleSettings() {
  settingsOpen.value = !settingsOpen.value;
  selected.value = null;
  movedItem.value = null;
}

/** Changes the sidebar from the settings. If it fails, loading puts back what was there. */
function changeSidebar(work: () => Promise<void>) {
  run(async () => {
    try {
      await work();
    } finally {
      await load();
    }
  });
}

function setPrTracking(on: boolean) {
  changeSidebar(async () => {
    await api.setPrTracking(on);
    // It's behind the settings, so there has to be something to go back to.
    if (!on && view.value === "review") view.value = "today";
  });
}

function arrange(views: View[]) {
  const moved = new Set(views);
  let next = 0;
  // Shown in the new order before it's saved.
  entries.value = entries.value.map((e) => (moved.has(e.view) ? entryOf(views[next++])! : e));
  changeSidebar(() => api.arrangeViews(views));
}

function deleteList(id: number) {
  changeSidebar(async () => {
    await api.deleteList(id);
    // It's behind the settings, so there has to be something to go back to.
    if (view.value === listView(id)) view.value = "inbox";
  });
}

/** Resolves to the new list's id, or to null if it couldn't be made. */
function createList(name: string) {
  return new Promise<number | null>((resolve) => {
    run(async () => {
      try {
        const id = await api.createList(name);
        await load();
        resolve(id);
      } finally {
        resolve(null);
      }
    });
  });
}

/** A list's mark when there's only room for icons. Can be an emoji. */
const initial = (name: string) => [...name.trim()][0]?.toUpperCase();

async function startNewList() {
  // There has to be room to type its name.
  collapsed.value = false;
  newList.value = "";
  await nextTick();
  newListInput.value?.focus();
}

async function saveNewList() {
  const name = newList.value?.trim();
  if (!name) return void (newList.value = null);
  const id = await createList(name);
  // A name that's taken can still be changed.
  if (id === null) return newListInput.value?.focus();
  newList.value = null;
  show(listView(id));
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
    if (item.id) await api.remove(item.id, false);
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

/** The title of the item just deleted, while the line to undo it shows. */
const deleted = ref<string | null>(null);
let deletedTimer = 0;

/** Deletes right away, because it can be undone. The next item is selected in its place. */
function remove(item: Item) {
  run(async () => {
    const place = items.value.findIndex((i) => i.id === item.id);
    await api.remove(item.id, true);
    const wasOpen = selected.value?.id === item.id;
    if (wasOpen) {
      selected.value = null;
      // The line to undo it is under the list.
      expanded.value = false;
    }
    if (movedItem.value?.id === item.id) movedItem.value = null;
    await load();
    const left = items.value;
    if (wasOpen && !selected.value && place >= 0) await select(left[Math.min(place, left.length - 1)]);
    deleted.value = item.title;
    window.clearTimeout(deletedTimer);
    deletedTimer = window.setTimeout(() => (deleted.value = null), 8000);
  });
}

/** Works after the line is gone too, one item at a time, until Jot quits. */
function undoRemove() {
  deleted.value = null;
  run(async () => {
    const item = await api.undoDelete();
    if (!item) return;
    await load();
    const listed = settingsOpen.value ? undefined : items.value.find((i) => i.id === item.id);
    await (listed ? select(listed) : follow(item));
  });
}

// Where the selection is in the list, kept when the selected item leaves it.
let position = 0;
watch([selected, listed], () => {
  const index = listed.value.findIndex((i) => i.id === selected.value?.id);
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
  const list = listed.value;
  const isListed = list.some((i) => i.id === selected.value?.id);
  // If the selected item has left the list, the next one is now in its place.
  const next = !selected.value ? 0 : isListed || by < 0 ? position + by : position;
  select(list[Math.max(0, Math.min(next, list.length - 1))]);
}

/** A due date keeps an item on Today, so putting it off seems to do nothing. */
function explainStaying(item: Item) {
  if (!isOnToday(item) || !item.dueOn || item.dueOn > dateIn(0)) return;
  const backToList = view.value === "today" && !!item.listId && !item.showOn;
  const putOff = backToList || item.later || (item.showOn ? item.showOn > dateIn(0) : item.waiting);
  if (!putOff) return;
  notice.value = `“${item.title}” stays on Today because of its due date.`;
}

/** Moves an item on Today, and shows it there before it's saved. */
function moveTo(item: Item, index: number) {
  const others = openItems.value.filter((i) => i.id !== item.id);
  if (openItems.value[index]?.id === item.id) return;
  const before = others[index]?.id ?? null;
  others.splice(index, 0, item);
  items.value = [...others, ...items.value.filter(isCrossedOff)];
  run(async () => {
    try {
      await api.moveToday(item.id, before);
    } finally {
      await load();
    }
  });
}

/** Set while an item on Today is dragged. */
const drag = ref<(RowDrag & { item: Item }) | null>(null);
/** A drag ends with a click on the item, which shouldn't also open it. */
let justDragged = false;

function startDrag(e: PointerEvent, item: Item) {
  if (view.value !== "today" || isCrossedOff(item) || e.button !== 0) return;
  if ((e.target as HTMLElement).closest("input, .row-trash, .pr-mark")) return;
  dragRow(e, {
    onDrag(to) {
      drag.value = to && { ...to, item };
      if (to) return;
      justDragged = true;
      // The click, if there is one, comes right after this.
      setTimeout(() => (justDragged = false));
    },
    onDrop: (to) => moveTo(item, to),
  });
}

function pick(item: Item) {
  if (!justDragged) selected.value = item;
}

/** Opens an item's PR in the browser, or its link field if there's no link to open yet. */
async function openPr(item: Item) {
  const address = webAddress(item.prLink ?? "");
  if (address) {
    return openUrl(address).catch((e) => (error.value = `Couldn't open the PR: ${e}`));
  }
  selected.value = item;
  await nextTick();
  await detail.value?.editPrLink();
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
    const crossedOff = listed && view.value === "today" && isCrossedOff(item);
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

/** Marks a task "PR open", or puts one in review back on Today. */
function setPr(item: Item, step: PrStep) {
  notice.value = "";
  if (step !== "open") return change(item.id, () => api.setPr(item.id, step));
  // Stays selected, so its link can be pasted.
  run(async () => {
    const wasListed = items.value.some((i) => i.id === item.id);
    const updated = await api.setPr(item.id, step);
    const stillSelected = selected.value?.id === item.id;
    if (stillSelected) selected.value = updated;
    await load();
    if (wasListed && !items.value.some((i) => i.id === item.id)) movedItem.value = updated;
    if (stillSelected) await detail.value?.editPrLink();
  });
}

/** Changes the day a PR was opened. It stays selected, also if that takes it off Today. */
function setPrOpened(item: Item, date: string) {
  run(async () => {
    const wasListed = items.value.some((i) => i.id === item.id);
    const updated = await api.setPrOpened(item.id, date);
    if (selected.value?.id === item.id) selected.value = updated;
    await load();
    const isListed = items.value.some((i) => i.id === item.id);
    if (wasListed && !isListed) movedItem.value = updated;
    else if (isListed && movedItem.value?.id === item.id) movedItem.value = null;
  });
}

const RESCHEDULE_KEYS: Record<string, Reschedule> = { t: "today", m: "tomorrow", n: "monday", l: "later" };

function onKeydown(e: KeyboardEvent) {
  // The shortcuts are for what's behind it.
  if (updateOpen.value) return;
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
  // In a text field, it undoes typing instead.
  if (e.metaKey && !e.shiftKey && !e.ctrlKey && !e.altKey && e.key.toLowerCase() === "z" && !typing) {
    e.preventDefault();
    undoRemove();
    return;
  }
  if (e.metaKey && !e.shiftKey && !e.ctrlKey && !e.altKey && e.key === ",") {
    e.preventDefault();
    toggleSettings();
    return;
  }
  if (e.metaKey && e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "s") {
    e.preventDefault();
    // It's out of sight while an item fills the window.
    if (!expanded.value) collapsed.value = !collapsed.value;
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
  if (settingsOpen.value) {
    if (e.key === "Escape") toggleSettings();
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
  if (item?.id && (e.key === "Backspace" || e.key === "Delete")) {
    e.preventDefault();
    remove(item);
    return;
  }
  if (!item?.id || item.status === "done") return;

  const key = e.key.toLowerCase();
  if (item.inReview && (key in RESCHEDULE_KEYS || key === "w" || key === "d")) {
    e.preventDefault();
    notice.value = `“${item.title}” is in review. Press P to put it back on Today.`;
    return;
  }
  if (key in RESCHEDULE_KEYS) change(item.id, () => api.reschedule(item.id, RESCHEDULE_KEYS[key]));
  else if (key === "w") toggleWaiting(item);
  else if (key === "p" && prTracking.value && item.kind === "task") {
    setPr(item, item.inReview ? "changesRequested" : "open");
  } else if (key === "x" && item.kind === "task") change(item.id, () => api.close(item.id, "notPlanned"));
  else if (key === "d") detail.value?.pickDate();
  else return;
  e.preventDefault();
}

function showDigest() {
  show("digest");
  // Jot may come forward while someone types elsewhere, so stray keys must not change anything.
  selected.value = null;
  dropCursor();
  refresh();
}

function showAlarm(itemId: number | null) {
  expanded.value = false;
  show("today");
  notice.value = "";
  run(async () => {
    // Alarms ring in every profile.
    const item = itemId ? await api.get(itemId).catch(() => null) : null;
    if (item && item.profileId !== profile.value?.id) {
      clearView();
      await api.openProfile(item.profileId);
    }
    await load();
    await select(items.value.find((i) => i.id === itemId));
  });
}

/** The new version that's downloaded and ready to install. */
const update = ref<NewVersion | null>(null);
/** Whether the window that says what's in it is open. */
const updateOpen = ref(false);
const installing = ref(false);
const updateError = ref("");

function showUpdate() {
  updateError.value = "";
  updateOpen.value = true;
}

/** Jot restarts right after, so this waits for what's still being saved. */
function installUpdate() {
  installing.value = true;
  updateError.value = "";
  run(async () => {
    try {
      await api.installUpdate();
    } catch (e) {
      installing.value = false;
      updateError.value = String(e);
    }
  });
}

// Coming back to the window the next morning should show the new day.
let listeners: Promise<UnlistenFn>[] = [];
let dayTimer = 0;
onMounted(() => {
  refresh();
  // In case it was ready before this could hear about it.
  run(async () => void (update.value ??= await api.readyUpdate()));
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
    listen<NewVersion>("update-ready", (e) => (update.value = e.payload)),
    listen<number | null>("alarm-clicked", (e) => showAlarm(e.payload)),
    listen<string[]>("alarms-rang", (e) => {
      notice.value = `Alarm: ${e.payload.join(", ")}`;
    }),
  ];
});
onUnmounted(() => {
  window.clearInterval(dayTimer);
  window.clearTimeout(deletedTimer);
  window.removeEventListener("focus", refresh);
  window.removeEventListener("keydown", onKeydown);
  for (const listener of listeners) listener.then((stop) => stop());
});
</script>

<template>
  <div class="app" :class="{ expanded, collapsed, settings: settingsOpen }" :style="columns.style.value">
    <!-- The window has no title bar of its own, so its edges move it. -->
    <div class="drag-strip" data-tauri-drag-region />
    <nav aria-label="Views" data-tauri-drag-region="deep">
      <button
        v-if="hasProfiles"
        type="button"
        class="nav switcher"
        :aria-label="`Profile: ${profile?.name}`"
        :title="collapsed ? profile?.name : 'Switch profile'"
        aria-haspopup="menu"
        :aria-expanded="switching"
        @click="switching = !switching"
      >
        <span v-if="collapsed" class="initial">{{ initial(profile?.name ?? "") }}</span>
        <template v-else>
          <span class="name">{{ profile?.name }}{{ isDev ? " (dev)" : "" }}</span>
          <AppIcon name="down" :weight="2.8" />
        </template>
      </button>
      <div v-else class="side-heading app-name">{{ isDev ? "Jot (dev)" : "Jot" }}</div>
      <div class="views">
        <template v-for="group in ['views', 'lists']" :key="group">
          <div v-if="group === 'lists'" class="side-heading">
            <span class="grow">Lists</span>
            <button type="button" aria-label="New list" title="New list" @click="startNewList">
              <AppIcon name="plus" :size="16" :weight="3" />
            </button>
          </div>
          <button
            v-for="entry in inSidebar.filter((e) => isList(e) === (group === 'lists'))"
            :key="entry.view"
            type="button"
            class="nav"
            :title="nameOf(entry)"
            :aria-current="entry.view === view && !settingsOpen ? 'page' : undefined"
            @click="show(entry.view)"
          >
            <span v-if="isList(entry) && collapsed" class="initial">{{ initial(nameOf(entry)) }}</span>
            <span v-else-if="isList(entry)" class="dot" />
            <AppIcon v-else :name="entry.view as IconName" />
            <span class="grow name">{{ nameOf(entry) }}</span>
            <span v-if="entry.count && entry.view !== 'done'" class="count">{{ entry.count }}</span>
          </button>
        </template>
        <form v-if="newList !== null" class="nav new-list" @submit.prevent="saveNewList">
          <span class="dot" />
          <input
            ref="newListInput"
            v-model="newList"
            class="grow"
            aria-label="Name of the new list"
            placeholder="Name"
            @keydown.esc.stop="newList = null"
            @blur="newList?.trim() || (newList = null)"
          />
        </form>
      </div>
      <CatFace class="cat" />
      <div class="side-foot">
        <button
          type="button"
          aria-label="Settings"
          title="Settings (⌘,)"
          :aria-pressed="settingsOpen"
          @click="toggleSettings"
        >
          <AppIcon name="settings" :size="18" :weight="2.2" />
        </button>
        <button
          v-if="update"
          type="button"
          class="update"
          :aria-label="`Jot ${update.version} is ready. See what’s new`"
          :title="`See what’s new in Jot ${update.version}`"
          @click="showUpdate"
        >
          <AppIcon v-if="collapsed" name="update" :size="18" :weight="2.2" />
          <template v-else>Update ready</template>
        </button>
        <button
          type="button"
          :aria-label="collapsed ? 'Expand the sidebar' : 'Collapse the sidebar'"
          :title="`${collapsed ? 'Expand' : 'Collapse'} the sidebar (⌃⌘S)`"
          @click="collapsed = !collapsed"
        >
          <AppIcon name="sidebar" :size="18" :weight="2.2" />
        </button>
      </div>
    </nav>

    <main>
      <div class="heading" data-tauri-drag-region="deep">
        <div>
          <h1>{{ title }}</h1>
          <p v-if="settingsOpen && hasProfiles" class="date">
            The sidebar, lists and extras here are only for {{ profile?.name }}
          </p>
          <p v-else-if="!settingsOpen && (view === 'digest' || view === 'today')" class="date">
            {{ longDate() }}<template v-if="view === 'digest' && hasProfiles"> · {{ profile?.name }}</template>
            <button
              v-if="view === 'today'"
              type="button"
              aria-label="Open the digest"
              title="Open the digest (⇧⌘U)"
              @click="show('digest')"
            >
              <AppIcon name="digest" />
            </button>
          </p>
        </div>
        <button v-if="!settingsOpen" type="button" class="new" title="New item (⌘N)" @click="addNew">
          <AppIcon name="plus" :size="18" :weight="3" /> New
        </button>
      </div>
      <p v-if="notice" class="notice" role="status">
        <span>{{ notice }}</span> <button type="button" @click="notice = ''">Dismiss</button>
      </p>
      <p v-if="movedItem" class="notice" role="status">
        <span>“{{ movedItem.title }}” moved to {{ placeOf(movedItem) }}.</span>
        <button type="button" @click="showMoved">Show</button>
      </p>
      <p v-if="error" class="notice error" role="alert">{{ error }}</p>

      <SidebarSettings
        v-if="settingsOpen"
        :entries="entries"
        :pr-tracking="prTracking"
        @rename="(view, name) => changeSidebar(() => api.renameView(view, name))"
        @show="(view, shown) => changeSidebar(() => api.showView(view, shown))"
        @arrange="arrange"
        @remove="deleteList"
        @pr-tracking="setPrTracking"
      >
        <ProfileSettings
          ref="profileSettings"
          :profiles="profiles"
          :create-profile="createProfile"
          @open="openProfile"
          @rename="(id, name) => changeSidebar(() => api.renameProfile(id, name))"
          @remove="(id, name) => changeSidebar(() => api.deleteProfile(id, name))"
        />
        <template #end>
          <UpdateSettings :update="update" @found="(found) => (update = found)" @show="showUpdate" />
        </template>
      </SidebarSettings>
      <div v-else class="list">
        <p v-if="loaded && !openItems.length && !isBlank" class="empty">{{ emptyText(view) }}</p>
        <ul v-if="blankPlace === 'top'">
          <li class="selected blank">New item</li>
        </ul>
        <section v-for="(group, i) in groups" :key="group.label">
          <h2 v-if="view === 'today' && group.label">
            <button
              type="button"
              class="fold"
              :aria-expanded="completedShown"
              @click="completedShown = !completedShown"
            >
              {{ group.label }} <span class="count">{{ group.items.length }}</span>
              <AppIcon name="down" :size="14" :weight="2.8" />
            </button>
          </h2>
          <h2 v-else-if="group.label">{{ group.label }}</h2>
          <ul v-if="completedShown || view !== 'today' || !group.label">
            <li v-if="blankPlace === 'later' && i === groups.length - 1" class="selected blank">New item</li>
            <li
              v-for="item in group.items"
              :key="item.id"
              :class="{
                selected: item.id === selected?.id,
                'crossed-off': isCrossedOff(item) && (view === 'today' || item.status === 'done'),
                compact: view === 'today' && isCrossedOff(item),
                'not-planned': item.closedAs === 'notPlanned',
                dragging: item.id === drag?.item.id,
              }"
              @pointerdown="startDrag($event, item)"
            >
              <button
                v-if="item.inReview && view !== 'today'"
                type="button"
                class="pr-mark first"
                :aria-label="`${prTip(item)}: ${item.title}`"
                :title="prTip(item)"
                @click="$event.detail < 2 && openPr(item)"
              >
                <AppIcon name="review" :size="20" />
              </button>
              <input
                v-else-if="item.kind === 'task'"
                type="checkbox"
                :checked="isCrossedOff(item)"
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
              <button
                v-if="hasPrMark(item)"
                type="button"
                class="pr-mark"
                :class="{ changes: !item.inReview }"
                :aria-label="`${prTip(item)}: ${item.title}`"
                :title="prTip(item)"
                @click="$event.detail < 2 && openPr(item)"
              >
                <AppIcon name="review" :size="18" :weight="2.4" />
              </button>
              <!-- The next row moves under the pointer, so a double click only counts once. -->
              <button
                type="button"
                class="row-trash"
                :aria-label="`Delete ${item.title}`"
                title="Delete (⌫)"
                @click="$event.detail < 2 && remove(item)"
              >
                <AppIcon name="trash" :size="18" :weight="2.2" />
              </button>
            </li>
            <li
              v-if="drag && !group.label"
              class="drop-line"
              aria-hidden="true"
              :style="{ top: `${drag.lineY}px` }"
            />
          </ul>
          <ul v-if="blankPlace === 'today' && !group.label">
            <li class="selected blank">New item</li>
          </ul>
        </section>
        <div v-if="view === 'digest'" class="digest-foot">
          <button v-if="inboxCount" type="button" @click="show('inbox')">
            <AppIcon name="inbox" />
            {{ inboxCount }} {{ inboxCount === 1 ? "item" : "items" }} in Inbox without a date
          </button>
          <button v-for="p in otherProfiles.filter((p) => p.today)" :key="p.id" type="button" @click="openProfile(p.id)">
            <span class="profile-dot" :data-color="p.color" />
            {{ p.today }} for today in {{ p.name }}
          </button>
        </div>
      </div>
      <p v-if="deleted !== null" class="toast" role="status">
        <span class="name">Deleted “{{ deleted }}”</span>
        <button type="button" title="Undo (⌘Z)" @click="undoRemove">Undo</button>
      </p>
    </main>

    <ItemDetail
      v-if="shown"
      ref="detail"
      :key="detailKey"
      :item="shown"
      :expanded="expanded"
      :lists="lists"
      :other-profiles="otherProfiles"
      :pr-tracking="prTracking"
      :create-list="createList"
      @focusin="startBlank"
      @save="(edit, moved) => save(shown!.id, edit, moved)"
      @close="(closedAs) => close(shown!.id, closedAs)"
      @pr="(step) => setPr(shown!, step)"
      @pr-opened="(date) => setPrOpened(shown!, date)"
      @profile="(id) => moveToProfile(shown!, id)"
      @remove="remove(shown!)"
      @toggle-expanded="setExpanded(!expanded)"
    />
    <p v-else-if="!settingsOpen" class="detail empty">Pick an item to see its notes.</p>

    <!-- Out here because the sidebar cuts off what's wider. -->
    <PopMenu
      v-if="switching"
      class="under-switcher"
      label="Profiles"
      :groups="profileMenu"
      @close="switching = false"
    />

    <!-- Last, so they're above the columns. Arrow keys move them too. -->
    <div
      v-for="divider in settingsOpen ? (['sidebar'] as const) : (['sidebar', 'detail'] as const)"
      :key="divider"
      class="divider"
      :class="`at-${divider}`"
      role="separator"
      aria-orientation="vertical"
      :aria-label="divider === 'sidebar' ? 'Width of the sidebar' : 'Width of the open item'"
      :aria-valuenow="columns.place(divider)"
      tabindex="0"
      @mousedown.prevent
      @pointerdown="columns.drag(divider, $event)"
      @dblclick="columns.reset(divider)"
      @keydown.left.stop.prevent="columns.nudge(divider, -1)"
      @keydown.right.stop.prevent="columns.nudge(divider, 1)"
    />
    <UpdateDialog
      v-if="update && updateOpen"
      :update="update"
      :installing="installing"
      :error="updateError"
      @install="installUpdate"
      @close="updateOpen = false"
    />
  </div>
</template>
