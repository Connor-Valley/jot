import { invoke } from "@tauri-apps/api/core";

export type View = "digest" | "inbox" | "today" | "upcoming" | "waiting" | "later" | "notes" | "done";
/** The days quick capture can pick. */
export type Day = "today" | "tomorrow";
export type Kind = "task" | "note";
/** The ways to finish an item. */
export type ClosedAs = "completed" | "notPlanned";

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
  /** Open, with a due date that has gone by. */
  pastDue: boolean;
  waiting: boolean;
  waitingOn: string | null;
  later: boolean;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
}

export type ItemEdit = Pick<
  Item,
  "title" | "notes" | "kind" | "showOn" | "alarmTime" | "dueOn" | "waiting" | "waitingOn" | "later"
>;

export type Reschedule = "today" | "tomorrow" | "later" | "toggleWaiting";

export const VIEWS: { id: View; label: string; empty: string }[] = [
  { id: "digest", label: "Digest", empty: "Nothing for today, and nothing you're waiting on." },
  { id: "inbox", label: "Inbox", empty: "Inbox is clear." },
  { id: "today", label: "Today", empty: "Nothing for today." },
  { id: "upcoming", label: "Upcoming", empty: "Nothing scheduled." },
  { id: "waiting", label: "Waiting", empty: "Not waiting on anything." },
  { id: "later", label: "Later", empty: "Nothing put off for later." },
  { id: "notes", label: "Notes", empty: "No notes yet." },
  { id: "done", label: "Done", empty: "Nothing finished yet." },
];

export const api = {
  list: (view: View) => invoke<Item[]>("list_view", { view }),
  counts: () => invoke<Record<View, number>>("view_counts"),
  create: (title: string, view: View) => invoke<Item>("create_item", { title, view }),
  capture: (title: string, notes: string, day: Day | null) =>
    invoke<void>("capture_item", { title, notes, day }),
  hideCapture: () => invoke<void>("hide_capture"),
  update: (id: number, edit: ItemEdit) => invoke<Item>("update_item", { id, edit }),
  reschedule: (id: number, change: Reschedule) =>
    invoke<Item>("reschedule_item", { id, change }),
  /** Puts an item on Today just above another, or at the end. */
  moveToday: (id: number, before: number | null) =>
    invoke<void>("move_today_item", { id, before }),
  /** Finishes an item, or reopens it with null. */
  close: (id: number, closedAs: ClosedAs | null) => invoke<Item>("close_item", { id, closedAs }),
  remove: (id: number) => invoke<void>("delete_item", { id }),
};

/** The local date `n` days from now, as YYYY-MM-DD. */
export function dateIn(n: number): string {
  const now = new Date();
  const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() + n);
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** An item that isn't saved yet, filled in the way `create_item` would for the view. */
export function blankItem(view: View): Item {
  const showOn = view === "today" ? dateIn(0) : view === "upcoming" ? dateIn(1) : null;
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
    createdAt: "",
    updatedAt: "",
    completedAt: null,
  };
}

export const isOnToday = (item: Item) =>
  item.status === "open" && !!item.listDay && item.listDay <= dateIn(0);

/** The view to find an item in. */
export function homeView(item: Item): View {
  if (item.status === "done") return "done";
  if (isOnToday(item)) return "today";
  if (item.later) return "later";
  if (item.listDay) return "upcoming";
  if (item.waiting) return "waiting";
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
