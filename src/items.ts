import { invoke } from "@tauri-apps/api/core";

type BuiltIn = "digest" | "inbox" | "today" | "review" | "waiting" | "later" | "notes" | "done";
/** A built-in view, or one of the user's own lists by its id. */
export type View = BuiltIn | `list:${number}`;
/** The days quick capture can pick. */
export type Day = "today" | "tomorrow" | "monday";
export type Kind = "task" | "note";
/** The ways to finish an item. */
export type ClosedAs = "completed" | "notPlanned";
/** The steps of a pull request set by hand. Completing an item in review marks it merged. */
export type PrStep = "open" | "changesRequested";

export interface Item {
  id: number;
  title: string;
  notes: string;
  kind: Kind;
  status: "open" | "done";
  /** How it was finished, or null while it's open. */
  closedAs: ClosedAs | null;
  /** Local date, YYYY-MM-DD. */
  showOn: string | null;
  /** Local time, HH:MM, on the `showOn` day. */
  alarmTime: string | null;
  /** Local date, YYYY-MM-DD. */
  dueOn: string | null;
  /** The day it gets onto Today: `showOn`, or `dueOn` if that's sooner. */
  listDay: string | null;
  /** Still to do, with a due date that has gone by. */
  pastDue: boolean;
  waiting: boolean;
  waitingOn: string | null;
  later: boolean;
  /** One of the user's own lists. */
  listId: number | null;
  profileId: number;
  prState: PrStep | "merged" | null;
  prLink: string | null;
  /** Its PR is open, so there's nothing to do for now. Never with PR tracking off. */
  inReview: boolean;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
}

export type ItemEdit = Pick<
  Item,
  "title" | "notes" | "kind" | "showOn" | "alarmTime" | "dueOn" | "waiting" | "waitingOn" | "later" | "listId" | "prLink"
>;

/** A view as it is in the sidebar, or would be if it's hidden. */
export interface SidebarEntry {
  view: View;
  /** A list's name, or the user's own name for a built-in view. */
  name: string | null;
  shown: boolean;
  count: number;
}

/** Such as Work or Personal, with its own items, lists, sidebar, extras and color. */
export interface Profile {
  id: number;
  name: string;
  /** One of the colors in theme.css. */
  color: string;
  /** The one everything shows. */
  open: boolean;
  /** How many items are on its Today. */
  today: number;
  /** How many items it has in all, finished ones too. */
  items: number;
}

/** An update that's downloaded and can be installed. */
export interface NewVersion {
  version: string;
  /** The version that's running now. */
  current: string;
  /** Its release notes, in markdown. */
  notes: string | null;
}

export type Reschedule = Day | "later" | "toggleWaiting";

const BUILT_IN: Record<BuiltIn, { label: string; empty: string }> = {
  digest: { label: "Digest", empty: "Nothing for today, and nothing you're waiting on." },
  inbox: { label: "Inbox", empty: "Inbox is clear." },
  today: { label: "Today", empty: "Nothing for today." },
  review: { label: "In review", empty: "No open PRs." },
  waiting: { label: "Waiting", empty: "Not waiting on anything." },
  later: { label: "Later", empty: "Nothing for later." },
  notes: { label: "Notes", empty: "No notes yet." },
  done: { label: "Done", empty: "Nothing finished yet." },
};

export const listView = (id: number): View => `list:${id}`;
/** The id of the list a view is, or null for a built-in one. */
export const listIdOf = (view: View) => (view.startsWith("list:") ? Number(view.slice(5)) : null);

export const usualName = (view: View) => BUILT_IN[view as BuiltIn]?.label ?? "List";
export const nameOf = (entry: SidebarEntry) => entry.name ?? usualName(entry.view);
export const emptyText = (view: View) => BUILT_IN[view as BuiltIn]?.empty ?? "Nothing in this list yet.";

/** Views the way Rust writes them. */
type RustView = BuiltIn | { list: number };
const toRust = (view: View): RustView => {
  const list = listIdOf(view);
  return list === null ? (view as BuiltIn) : { list };
};
const fromRust = (view: RustView): View => (typeof view === "string" ? view : listView(view.list));

export const api = {
  list: (view: View) => invoke<Item[]>("list_view", { view: toRust(view) }),
  /** Inbox and Today, the other built-in views, then the user's lists, hidden ones too. */
  sidebar: async (): Promise<SidebarEntry[]> => {
    const entries = await invoke<(Omit<SidebarEntry, "view"> & { view: RustView })[]>("sidebar");
    return entries.map((entry) => ({ ...entry, view: fromRust(entry.view) }));
  },
  /** Every profile, oldest first. The other calls are about the open one. */
  profiles: () => invoke<Profile[]>("profiles"),
  /** Makes a profile, but doesn't open it yet. */
  createProfile: (name: string) => invoke<number>("create_profile", { name }),
  openProfile: (id: number) => invoke<void>("open_profile", { id }),
  renameProfile: (id: number, name: string) => invoke<void>("rename_profile", { id, name }),
  /** Deletes a profile with everything in it. Takes its name, to be sure. */
  deleteProfile: (id: number, name: string) => invoke<void>("delete_profile", { id, name }),
  /** The lists in any profile's sidebar. */
  profileLists: (profile: number) => invoke<{ id: number; name: string }[]>("profile_lists", { profile }),
  createList: (name: string) => invoke<number>("create_list", { name }),
  /** Deletes a list but not its items. */
  deleteList: (id: number) => invoke<void>("delete_list", { id }),
  /** An empty name gives a built-in view its usual one back. */
  renameView: (view: View, name: string) => invoke<void>("rename_view", { view: toRust(view), name }),
  showView: (view: View, shown: boolean) => invoke<void>("show_view", { view: toRust(view), shown }),
  /** Takes every list, or every built-in view that can move, in their new order. */
  arrangeViews: (views: View[]) => invoke<void>("arrange_views", { views: views.map(toRust) }),
  /** In review is only in the sidebar's entries while it's on. */
  setPrTracking: (on: boolean) => invoke<void>("set_pr_tracking", { on }),
  create: (title: string, view: View) => invoke<Item>("create_item", { title, view: toRust(view) }),
  /** An item from any profile. */
  get: (id: number) => invoke<Item>("get_item", { id }),
  capture: (title: string, notes: string, day: Day | null, listId: number | null, profile: number) =>
    invoke<void>("capture_item", { title, notes, day, listId, profile }),
  hideCapture: () => invoke<void>("hide_capture"),
  update: (id: number, edit: ItemEdit) => invoke<Item>("update_item", { id, edit }),
  reschedule: (id: number, change: Reschedule) =>
    invoke<Item>("reschedule_item", { id, change }),
  /** Puts an item on Today just above another, or at the end. */
  moveToday: (id: number, before: number | null) =>
    invoke<void>("move_today_item", { id, before }),
  /** Puts a task in In review, or back on Today because changes were requested. */
  setPr: (id: number, state: PrStep) => invoke<Item>("set_item_pr", { id, state }),
  /** Changes the day an open PR was opened, as YYYY-MM-DD. */
  setPrOpened: (id: number, date: string) => invoke<Item>("set_pr_opened", { id, date }),
  /** Moves an item to another profile, out of its list. */
  setProfile: (id: number, profile: number) => invoke<Item>("set_item_profile", { id, profile }),
  /** Finishes an item, or reopens it with null. */
  close: (id: number, closedAs: ClosedAs | null) => invoke<Item>("close_item", { id, closedAs }),
  remove: (id: number, undoable: boolean) => invoke<void>("delete_item", { id, undoable }),
  /** Brings back the item deleted last, or null if there's none. Jot forgets them when it quits. */
  undoDelete: () => invoke<Item | null>("undo_delete"),
  /** The new version that's ready to install, if any. */
  readyUpdate: () => invoke<NewVersion | null>("ready_update"),
  /** Looks for a new version now and downloads it. Null means this is the latest. */
  checkForUpdate: () => invoke<NewVersion | null>("check_for_update"),
  /** Restarts Jot, so it only comes back if something went wrong. */
  installUpdate: () => invoke<void>("install_update"),
};

/** Gives the window a profile's color, and remembers it so the next launch starts with it. */
export function showColor(color: string) {
  document.documentElement.dataset.color = color;
  localStorage.setItem("color", color);
}

/** The local date `n` days from now, as YYYY-MM-DD. */
export function dateIn(n: number): string {
  const now = new Date();
  return localDate(new Date(now.getFullYear(), now.getMonth(), now.getDate() + n));
}

/** The coming Monday, as YYYY-MM-DD. On a Monday, that's the next one. */
export const nextMonday = () => dateIn((8 - new Date().getDay()) % 7 || 7);

/** "Monday, Jan 4", so it's clear which one. */
export function mondayLabel(): string {
  const [year, month, day] = nextMonday().split("-").map(Number);
  const date = new Date(year, month - 1, day);
  return `Monday, ${date.toLocaleDateString(undefined, { month: "short", day: "numeric" })}`;
}

function localDate(date: Date): string {
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** An item that isn't saved yet, filled in the way `create_item` would for the view. */
export function blankItem(view: View): Item {
  const showOn = view === "today" ? dateIn(0) : null;
  return {
    id: 0,
    title: "",
    notes: "",
    kind: view === "notes" ? "note" : "task",
    status: "open",
    closedAs: null,
    showOn,
    alarmTime: null,
    dueOn: null,
    listDay: showOn,
    pastDue: false,
    waiting: view === "waiting",
    waitingOn: null,
    later: view === "later",
    listId: listIdOf(view),
    profileId: 0,
    prState: null,
    prLink: null,
    inReview: false,
    createdAt: "",
    updatedAt: "",
    completedAt: null,
  };
}

export const isOnToday = (item: Item) =>
  item.status === "open" && !item.inReview && !!item.listDay && item.listDay <= dateIn(0);

/** Finished, or off your plate while its PR is open. */
export const isCrossedOff = (item: Item) => item.status === "done" || item.inReview;

/** The view to find an item in. */
export function homeView(item: Item): View {
  if (item.status === "done") return "done";
  if (item.inReview) return "review";
  if (isOnToday(item)) return "today";
  if (item.later || item.listDay) return "later";
  if (item.waiting) return "waiting";
  if (item.listId) return listView(item.listId);
  return item.kind === "note" ? "notes" : "inbox";
}

/** An HH:MM time the way this Mac writes it, such as "3:00 PM". */
export function timeLabel(time: string): string {
  const [hour, minute] = time.split(":").map(Number);
  return new Date(2000, 0, 1, hour, minute).toLocaleTimeString(undefined, {
    hour: "numeric",
    minute: "2-digit",
  });
}

/** A day in a sentence: "yesterday", "Monday" within a week either way, or "Dec 12". */
function dayInText(date: string): string {
  if (date === dateIn(-1)) return "yesterday";
  if (date === dateIn(0)) return "today";
  if (date === dateIn(1)) return "tomorrow";
  const [year, month, day] = date.split("-").map(Number);
  const target = new Date(year, month - 1, day);
  if (date > dateIn(-7) && date < dateIn(7)) {
    return target.toLocaleDateString(undefined, { weekday: "long" });
  }
  return target.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: year === new Date().getFullYear() ? undefined : "numeric",
  });
}

export const dueLabel = (item: Item) =>
  `${item.pastDue ? "Was due" : "Due"} ${dayInText(item.dueOn!)}`;

/** How long an unfinished item has been carried over, or nothing if it's new today. */
export const sinceLabel = (item: Item) =>
  item.status === "open" && item.showOn && item.showOn < dateIn(0)
    ? `On your list since ${dayInText(item.showOn)}`
    : "";

/** How and which day a finished item was finished, such as "Completed yesterday". */
export function closedLabel(item: Item, prTracking: boolean): string {
  const how =
    item.closedAs === "notPlanned"
      ? "Marked not planned"
      : prTracking && item.prState === "merged"
        ? "PR merged"
        : "Completed";
  return item.completedAt ? `${how} ${dayInText(localDate(new Date(item.completedAt)))}` : how;
}

/** The same with the time, such as "Completed today at 4:12 PM". */
export function closedAtLabel(item: Item, prTracking: boolean): string {
  const label = closedLabel(item, prTracking);
  if (!item.completedAt) return label;
  const at = new Date(item.completedAt);
  return `${label} at ${timeLabel(`${at.getHours()}:${at.getMinutes()}`)}`;
}

/** The day the PR of an item in review was opened, as YYYY-MM-DD. */
export const prOpenedOn = (item: Item) => localDate(new Date(item.completedAt!));

/** How long the PR of an item in review has been open. */
export function prSinceLabel(item: Item): string {
  const day = prOpenedOn(item);
  return day === dateIn(0) ? "PR opened today" : `PR open since ${dayInText(day)}`;
}

/** The address a pasted link opens, or null if it isn't one. */
export function webAddress(link: string): string | null {
  const text = link.trim();
  if (!text || /\s/.test(text)) return null;
  const address = /^https?:\/\//i.test(text) ? text : `https://${text}`;
  try {
    return new URL(address).hostname.includes(".") ? address : null;
  } catch {
    return null;
  }
}

/** "Today", "Tomorrow", or a short date such as "Fri, Jan 2". */
export function dayLabel(date: string): string {
  const [year, month, day] = date.split("-").map(Number);
  const target = new Date(year, month - 1, day);
  const now = new Date();
  const isDaysAhead = (n: number) =>
    target.getTime() === new Date(now.getFullYear(), now.getMonth(), now.getDate() + n).getTime();

  if (isDaysAhead(0)) return "Today";
  if (isDaysAhead(1)) return "Tomorrow";
  return target.toLocaleDateString(undefined, {
    weekday: "short",
    month: "short",
    day: "numeric",
    year: year === now.getFullYear() ? undefined : "numeric",
  });
}
