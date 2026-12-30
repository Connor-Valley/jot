import { invoke } from "@tauri-apps/api/core";

export type View = "digest" | "inbox" | "today" | "upcoming" | "waiting" | "later" | "notes" | "done";
/** The days quick capture can pick. */
export type Day = "today" | "tomorrow";
export type Kind = "task" | "note";

export interface Item {
  id: number;
  title: string;
  notes: string;
  kind: Kind;
  status: "open" | "done";
  /** Local date, YYYY-MM-DD. */
  showOn: string | null;
  /** Local time, HH:MM, on the `showOn` day. */
  alarmTime: string | null;
  overdue: boolean;
  waiting: boolean;
  waitingOn: string | null;
  later: boolean;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
}

export type ItemEdit = Pick<
  Item,
  "title" | "notes" | "kind" | "showOn" | "alarmTime" | "waiting" | "waitingOn" | "later"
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
  { id: "done", label: "Done", empty: "Nothing completed yet." },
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
  setDone: (id: number, done: boolean) => invoke<Item>("set_item_done", { id, done }),
  remove: (id: number) => invoke<void>("delete_item", { id }),
};

/** The local date `n` days from now, as YYYY-MM-DD. */
export function dateIn(n: number): string {
  const now = new Date();
  const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() + n);
  const pad = (part: number) => String(part).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}

/** The view to find an item in. */
export function homeView(item: Item): View {
  if (item.status === "done") return "done";
  if (item.showOn) return item.showOn <= dateIn(0) ? "today" : "upcoming";
  if (item.later) return "later";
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
