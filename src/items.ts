import { invoke } from "@tauri-apps/api/core";

export type View = "inbox" | "today" | "upcoming" | "waiting" | "later" | "notes" | "done";
export type Kind = "task" | "note";

export interface Item {
  id: number;
  title: string;
  notes: string;
  kind: Kind;
  status: "open" | "done";
  /** Local date, YYYY-MM-DD. */
  showOn: string | null;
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
  "title" | "notes" | "kind" | "showOn" | "waiting" | "waitingOn" | "later"
>;

export const VIEWS: { id: View; label: string; empty: string }[] = [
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
  update: (id: number, edit: ItemEdit) => invoke<Item>("update_item", { id, edit }),
  setDone: (id: number, done: boolean) => invoke<Item>("set_item_done", { id, done }),
  remove: (id: number) => invoke<void>("delete_item", { id }),
};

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
