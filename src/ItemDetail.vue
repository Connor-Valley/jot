<script setup lang="ts">
import { openUrl } from "@tauri-apps/plugin-opener";
import { computed, nextTick, reactive, ref, watch } from "vue";
import AppIcon from "./AppIcon.vue";
import {
  closedAtLabel,
  dateIn,
  dayLabel,
  mondayLabel,
  nextMonday,
  prOpenedOn,
  prSinceLabel,
  sinceLabel,
  timeLabel,
  webAddress,
  type ClosedAs,
  type Item,
  type ItemEdit,
  type PrStep,
} from "./items";
import NotesEditor from "./NotesEditor.vue";
import PopMenu, { type MenuItem } from "./PopMenu.vue";

// Keyed by item id in the parent, so the draft always belongs to one item.
const props = defineProps<{
  item: Item;
  expanded: boolean;
  lists: { id: number; name: string; shown: boolean }[];
  /** The profiles it can be moved to. */
  otherProfiles: { id: number; name: string }[];
  /** Whether tasks can be marked "PR open". */
  prTracking: boolean;
  /** Resolves to the new list's id, or to null if it couldn't be made. */
  createList: (name: string) => Promise<number | null>;
}>();
const emit = defineEmits<{
  /** `moved` means the item may now belong to a different view. */
  save: [edit: ItemEdit, moved: boolean];
  /** Finishes the item, or reopens it with null. */
  close: [closedAs: ClosedAs | null];
  pr: [step: PrStep];
  /** Changes the day its PR was opened. */
  prOpened: [date: string];
  /** Moves the item to another profile. */
  profile: [id: number];
  remove: [];
  toggleExpanded: [];
}>();

const draft = reactive({
  title: props.item.title,
  notes: props.item.notes,
  waitingOn: props.item.waitingOn ?? "",
  prLink: props.item.prLink ?? "",
  ...placement(props.item),
});
// The time being picked. It only becomes the item's alarm with the Set alarm button.
const alarmInput = ref(props.item.alarmTime ?? "");
/** The menu open above the floating bar. */
const menu = ref<"" | "when" | "list" | "more">("");
/** Whether the date menu was opened from the day under the title. */
const underDay = ref(false);
const dateInput = ref<HTMLInputElement>();
const openedInput = ref<HTMLInputElement>();
const dueInput = ref<HTMLInputElement>();
const alarmField = ref<HTMLInputElement>();
/** Shows a date or alarm field that is otherwise hidden, after its button. */
const pickingDate = ref(false);
const pickingOpened = ref(false);
const addingDue = ref(false);
const addingAlarm = ref(false);
/** The name being typed for a new list to put it in, or null while there isn't one. */
const newList = ref<string | null>(null);
const newListInput = ref<HTMLInputElement>();
const titleInput = ref<HTMLTextAreaElement>();
const waitingOnInput = ref<HTMLInputElement>();
const prLinkInput = ref<HTMLInputElement>();
const notesEditor = ref<InstanceType<typeof NotesEditor>>();
let lastTitle = props.item.title;

function placement(item: Item) {
  return {
    kind: item.kind,
    showOn: item.showOn ?? "",
    alarmTime: item.alarmTime ?? "",
    dueOn: item.dueOn ?? "",
    waiting: item.waiting,
    later: item.later,
    listId: item.listId,
  };
}

// Saving can change these (a date clears "later"), but never overwrite text mid-typing.
watch(
  () => props.item,
  (item) => {
    Object.assign(draft, placement(item));
    // A shortcut key may have done what the menu was opened for.
    menu.value = "";
  },
);

watch(
  () => props.item.alarmTime,
  (time) => (alarmInput.value = time ?? ""),
);

/** A new alarm rings on the item's day, or today if it's already on the list. */
const alarmDay = computed(() => {
  const today = dateIn(0);
  if (draft.dueOn && draft.dueOn <= today) return today;
  return draft.showOn && draft.showOn < today ? today : draft.showOn;
});

/** Whether a time is over on a day, so an alarm then would never ring. */
function hasPassed(time: string, day = alarmDay.value) {
  const now = new Date();
  const clock = [now.getHours(), now.getMinutes()].map((n) => String(n).padStart(2, "0")).join(":");
  return `${day}T${time}` <= `${dateIn(0)}T${clock}`;
}

const alarmStatus = computed(() => {
  if (alarmInput.value !== draft.alarmTime) {
    if (alarmInput.value && hasPassed(alarmInput.value)) return "That time has already passed.";
    return draft.alarmTime ? `Not saved. Still set for ${timeLabel(draft.alarmTime)}.` : "";
  }
  if (!draft.alarmTime) return "";
  const label = timeLabel(draft.alarmTime);
  return hasPassed(draft.alarmTime, draft.showOn) ? `Alarm was at ${label}` : `✓ Alarm set for ${label}`;
});

function save(moved: boolean) {
  emit(
    "save",
    {
      ...draft,
      // A new item can start with its notes. With no text at all, it isn't saved.
      title: draft.title.trim() || lastTitle || (draft.notes.trim() ? "New item" : ""),
      showOn: draft.showOn || null,
      alarmTime: draft.alarmTime || null,
      dueOn: draft.dueOn || null,
      waitingOn: draft.waitingOn || null,
      prLink: draft.prLink.trim() || null,
    },
    moved,
  );
}

function setNotes(notes: string) {
  draft.notes = notes;
  save(false);
}

/** The title wraps, but it's still one line of text. */
function onTitleInput(e: Event) {
  const field = e.target as HTMLTextAreaElement;
  if (/[\r\n]/.test(field.value)) {
    const cursor = field.selectionStart;
    field.value = field.value.replace(/[\r\n]/g, " ");
    field.setSelectionRange(cursor, cursor);
    draft.title = field.value;
  }
  save(false);
}

function leaveTitle() {
  if (draft.title.trim()) lastTitle = draft.title;
  else draft.title = lastTitle;
}

/** Enter in the title goes on to the notes, unless it's picking a word from an input method. */
function onTitleEnter(e: KeyboardEvent) {
  if (e.isComposing || e.keyCode === 229) return;
  if (e.metaKey) return; // Cmd+Enter completes.
  e.preventDefault();
  if (draft.title.trim()) notesEditor.value?.focus();
}

const valueOf = (e: Event) => (e.target as HTMLInputElement).value;

async function addDue() {
  addingDue.value = true;
  await nextTick();
  dueInput.value?.focus();
}

function clearDue() {
  addingDue.value = false;
  if (!draft.dueOn) return;
  draft.dueOn = "";
  save(true);
}

const alarmShown = computed(() => !props.item.inReview && !!alarmDay.value && (!!draft.alarmTime || addingAlarm.value));

async function addAlarm() {
  addingAlarm.value = true;
  await nextTick();
  alarmField.value?.focus();
}

function clearAlarm() {
  addingAlarm.value = false;
  if (draft.alarmTime) setAlarm("");
  else alarmInput.value = "";
}

const isToday = computed(() => {
  if (props.item.inReview) return false;
  const today = dateIn(0);
  return [draft.showOn, draft.dueOn].some((day) => day && day <= today);
});

// A date and "later" replace each other, and waiting takes an item off Today. A blank
// item has to show that before it's saved.
function setDate(date: string) {
  draft.showOn = date;
  if (date) draft.later = false;
  save(true);
}

function setTomorrow() {
  pickingDate.value = false;
  setDate(dateIn(1));
}

function setMonday() {
  pickingDate.value = false;
  setDate(nextMonday());
}

function clearDate() {
  pickingDate.value = false;
  draft.later = false;
  setDate("");
}

async function openPicker(input: HTMLInputElement | undefined) {
  input?.focus();
  try {
    input?.showPicker();
  } catch {
    // The field has focus, so the date can still be typed.
  }
}

async function pickDate() {
  menu.value = "";
  pickingDate.value = true;
  await nextTick();
  await openPicker(dateInput.value);
}

async function pickOpened() {
  pickingOpened.value = true;
  await nextTick();
  await openPicker(openedInput.value);
}

function setOpened(date: string) {
  // While a year is being typed, it's a date long ago.
  if (date > "2000" && date <= dateIn(0) && date !== prOpenedOn(props.item)) emit("prOpened", date);
}

/** One in a list goes back to just being there. */
function setLater() {
  pickingDate.value = false;
  draft.later = !draft.listId;
  draft.showOn = "";
  save(true);
}

async function setWaiting(waiting: boolean) {
  draft.waiting = waiting;
  if (waiting && draft.showOn <= dateIn(0)) draft.showOn = "";
  save(true);
  await nextTick();
  waitingOnInput.value?.focus();
}

const listName = computed(() => props.lists.find((list) => list.id === draft.listId)?.name);

function setList(id: number | null) {
  draft.listId = id;
  if (id) draft.later = false;
  save(true);
}

async function startNewList() {
  newList.value = "";
  await nextTick();
  newListInput.value?.focus();
}

async function saveNewList() {
  const name = newList.value?.trim();
  if (!name) return void (newList.value = null);
  const id = await props.createList(name);
  // A name that's taken can still be changed.
  if (id === null) return newListInput.value?.focus();
  newList.value = null;
  setList(id);
}

/** Whether the alarm rang on an earlier day, so the same time can be set again. */
const alarmIsOld = computed(() => !!draft.alarmTime && draft.showOn < dateIn(0));

/** One that's already on the list keeps the day it was added. */
function setToday() {
  pickingDate.value = false;
  if (draft.showOn && draft.showOn <= dateIn(0)) return;
  setDate(dateIn(0));
}

function setAlarm(time: string) {
  if (time && hasPassed(time)) return;
  if (time) draft.showOn = alarmDay.value;
  draft.alarmTime = time;
  save(true);
}

/** The day it's on a list, the same way as `listDay` for a saved item. */
const day = computed(() => [draft.showOn, draft.dueOn].filter(Boolean).sort()[0] ?? "");

/** Where the item is now, or when it was finished, under its title. */
const where = computed(() => {
  const { item } = props;
  if (item.status === "done") return closedAtLabel(item, props.prTracking);
  if (item.inReview) return "In review";
  if (isToday.value) return "Today";
  if (draft.later) return "Later";
  if (day.value) return dayLabel(day.value);
  if (draft.waiting) return "Waiting";
  return listName.value ?? "No date";
});

/** With the PR open its day doesn't matter, so this takes the place of the date menu. */
const prMenu = computed<MenuItem[][]>(() => [
  [
    { label: "In review", checked: true, run: () => {} },
    { label: "Changes requested", hint: "P", checked: false, run: () => emit("pr", "changesRequested") },
    { label: "Merged", hint: "⌘↩", checked: false, run: () => emit("close", "completed") },
  ],
]);

/** The PR's link has a place once there's a PR, and stays while it has one. */
const prShown = computed(
  () => props.prTracking && draft.kind === "task" && (!!props.item.prState || !!draft.prLink),
);
const prAddress = computed(() => webAddress(draft.prLink));

function openPrLink() {
  if (prAddress.value) openUrl(prAddress.value).catch((e) => console.error("couldn't open the link:", e));
}

const whenLabel = computed(() => (props.item.inReview ? "Pull request" : "Move to another day"));
const whenMenu = computed<MenuItem[][]>(() => {
  if (props.item.inReview) return prMenu.value;
  const { showOn, later, listId } = draft;
  const [today, tomorrow, monday] = [dateIn(0), dateIn(1), nextMonday()];
  return [
    [
      { label: "Today", hint: "T", checked: !!showOn && showOn <= today, run: setToday },
      { label: "Tomorrow", hint: "M", checked: showOn === tomorrow, run: setTomorrow },
      { label: mondayLabel(), hint: "N", checked: showOn === monday, run: setMonday },
      listId
        ? { label: "Back to list", hint: "L", checked: !showOn, run: setLater }
        : { label: "Later", hint: "L", checked: later, run: setLater },
      { label: "Pick a date…", hint: "D", checked: showOn > tomorrow && showOn !== monday, run: pickDate },
      ...(listId ? [] : [{ label: "No date", checked: !showOn && !later, run: clearDate }]),
    ],
  ];
});

const listMenu = computed<MenuItem[][]>(() => {
  // A hidden list is only here for what's already in it.
  const lists = props.lists
    .filter((list) => list.shown || list.id === draft.listId)
    .map((list) => ({ label: list.name, checked: list.id === draft.listId, run: () => setList(list.id) }));
  const rest: MenuItem[] = [{ label: "New list…", run: startNewList }];
  if (draft.listId) rest.unshift({ label: "No list", run: () => setList(null) });
  return [lists, rest].filter((group) => group.length);
});

const moreMenu = computed<MenuItem[][]>(() => {
  const { item } = props;
  const isTask = draft.kind === "task";
  // A blank item isn't saved yet, so there's nothing to finish or delete.
  const finish: MenuItem[] =
    item.id && isTask && item.status === "open"
      ? [{ label: "Not planned", hint: "X", run: () => emit("close", "notPlanned") }]
      : [];
  if (finish.length && props.prTracking && !item.inReview) {
    finish.unshift({ label: "PR open", hint: "P", run: () => emit("pr", "open") });
  }
  const waiting: MenuItem = {
    label: draft.waiting ? "Stop waiting" : "Waiting on…",
    hint: "W",
    run: () => setWaiting(!draft.waiting),
  };
  const set: MenuItem[] = [
    // A finished item keeps this out of sight, for when it's reopened.
    ...(item.status === "open" ? [waiting] : []),
    { label: "Due date…", run: addDue },
    // An alarm rings on the item's day, so it needs one.
    { label: "Alarm…", hint: alarmDay.value ? "" : "needs a date", disabled: !alarmDay.value, run: addAlarm },
  ];
  const rare: MenuItem[] = [
    { label: isTask ? "Turn into a note" : "Turn into a task", run: () => setKind(isTask ? "note" : "task") },
    { label: props.expanded ? "Back to tasks" : "Fill the window", hint: "⇧⌘F", run: () => emit("toggleExpanded") },
  ];
  if (item.id) rare.push({ label: "Delete", hint: "⌫", danger: true, run: () => emit("remove") });
  const move: MenuItem[] = item.id
    ? props.otherProfiles.map(({ id, name }) => ({ label: `Move to ${name}`, run: () => emit("profile", id) }))
    : [];
  // Nothing to plan while the PR is open.
  return [finish, item.inReview ? [] : set, move, rare].filter((group) => group.length);
});

const finishLabel = computed(() =>
  props.item.status === "done" ? "Reopen" : props.item.inReview ? "Merged" : "Done",
);

function setKind(kind: Item["kind"]) {
  draft.kind = kind;
  save(true);
}

function toggleWhen(fromDay: boolean) {
  underDay.value = fromDay;
  toggleMenu("when");
}

const toggleMenu = (name: "when" | "list" | "more") => (menu.value = menu.value ? "" : name);

defineExpose({
  focusTitle() {
    titleInput.value?.focus();
  },
  pickDate,
  async editWaitingOn() {
    await nextTick();
    waitingOnInput.value?.focus();
  },
  async editPrLink() {
    await nextTick();
    prLinkInput.value?.focus();
  },
});
</script>

<template>
  <section
    class="detail"
    :class="{ finished: item.status === 'done', 'not-planned': item.closedAs === 'notPlanned' }"
    aria-label="Item details"
  >
    <button v-if="expanded" type="button" class="pill back" @click="emit('toggleExpanded')">
      <AppIcon name="back" :weight="3" /> Back to tasks <kbd>⇧⌘F</kbd>
    </button>

    <!-- The copy in data-text makes the box as tall as the title. -->
    <div class="title" :data-text="draft.title">
      <textarea
        ref="titleInput"
        v-model="draft.title"
        rows="1"
        aria-label="Title"
        placeholder="What needs doing?"
        @keydown.enter="onTitleEnter"
        @input="onTitleInput"
        @blur="leaveTitle"
      />
    </div>
    <div class="where">
      <button
        type="button"
        class="day"
        :title="whenLabel"
        aria-haspopup="menu"
        :aria-expanded="menu === 'when' && underDay"
        @click="toggleWhen(true)"
      >
        <span v-if="item.status === 'done'" class="closed-mark"><AppIcon name="check" :size="12" :weight="4" /></span>
        {{ where }}
      </button>
      <span v-if="isToday && sinceLabel(item)">{{ sinceLabel(item) }}</span>
      <button v-if="item.inReview" type="button" class="opened" title="Change the day it was opened" @click="pickOpened">
        {{ prSinceLabel(item) }}
      </button>
      <span v-if="prTracking && item.prState === 'changesRequested'">Changes requested</span>
      <span v-if="listName && listName !== where">{{ listName }}</span>
      <PopMenu
        v-if="menu === 'when' && underDay"
        class="under-day"
        :label="whenLabel"
        :groups="whenMenu"
        @close="menu = ''"
      />
    </div>

    <!-- Only what the item has, or what was just picked in a menu. -->
    <div class="fields">
      <form v-if="newList !== null" class="field" @submit.prevent="saveNewList">
        <label>
          New list
          <input ref="newListInput" v-model="newList" placeholder="Name" />
        </label>
        <button v-if="newList.trim()" type="submit" class="set">Add</button>
        <button type="button" aria-label="Cancel new list" @click="newList = null">
          <AppIcon name="close" :size="14" :weight="3" />
        </button>
      </form>
      <span v-if="pickingDate" class="field">
        <label>
          Show on
          <input ref="dateInput" :value="draft.showOn" type="date" @change="setDate(valueOf($event))" />
        </label>
        <button type="button" aria-label="Close" @click="pickingDate = false">
          <AppIcon name="close" :size="14" :weight="3" />
        </button>
      </span>
      <span v-if="item.inReview && pickingOpened" class="field">
        <label>
          PR opened
          <input
            ref="openedInput"
            :value="prOpenedOn(item)"
            type="date"
            :max="dateIn(0)"
            @change="setOpened(valueOf($event))"
          />
        </label>
        <button type="button" aria-label="Close" @click="pickingOpened = false">
          <AppIcon name="close" :size="14" :weight="3" />
        </button>
      </span>
      <span v-if="!item.inReview && (draft.dueOn || addingDue)" class="field" :class="{ 'past-due': item.pastDue }">
        <label>
          Due
          <input ref="dueInput" v-model="draft.dueOn" type="date" @change="save(true)" />
        </label>
        <button type="button" aria-label="Clear due date" @click="clearDue">
          <AppIcon name="close" :size="14" :weight="3" />
        </button>
      </span>
      <form v-if="alarmShown" class="field" @submit.prevent="setAlarm(alarmInput)">
        <label>
          Alarm
          <input ref="alarmField" v-model="alarmInput" type="time" />
        </label>
        <button
          v-if="alarmInput !== draft.alarmTime || !draft.alarmTime || alarmIsOld"
          type="submit"
          class="set"
          :disabled="!alarmInput || hasPassed(alarmInput)"
        >
          {{ draft.alarmTime ? "Save alarm" : "Set alarm" }}
        </button>
        <button type="button" :aria-label="draft.alarmTime ? 'Clear alarm' : 'Cancel alarm'" @click="clearAlarm">
          <AppIcon name="close" :size="14" :weight="3" />
        </button>
      </form>
      <span v-if="alarmShown && alarmStatus" class="hint" role="status">{{ alarmStatus }}</span>
      <span v-if="prShown" class="field wide">
        <label>
          PR
          <input
            ref="prLinkInput"
            v-model="draft.prLink"
            aria-label="Link to the PR"
            placeholder="paste its link, if you like"
            spellcheck="false"
            @input="save(false)"
            @keydown.enter="prLinkInput?.blur()"
          />
        </label>
        <button v-if="prAddress" type="button" aria-label="Open the PR" title="Open the PR" @click="openPrLink">
          <AppIcon name="open" :weight="2.8" />
        </button>
      </span>
      <label v-if="draft.waiting && item.status === 'open' && !item.inReview" class="field wide quiet">
        Waiting on
        <input ref="waitingOnInput" v-model="draft.waitingOn" placeholder="who or what?" @input="save(false)" />
      </label>
    </div>

    <NotesEditor ref="notesEditor" :text="item.notes" :covered-below="90" @change="setNotes" />

    <PopMenu
      v-if="menu === 'when' && !underDay"
      class="above-dock"
      :label="whenLabel"
      :groups="whenMenu"
      @close="menu = ''"
    />
    <PopMenu v-if="menu === 'list'" class="above-dock" label="Put in a list" :groups="listMenu" @close="menu = ''" />
    <PopMenu v-if="menu === 'more'" class="above-dock" label="More actions" :groups="moreMenu" @close="menu = ''" />
    <div class="dock">
      <button
        v-if="item.id && item.kind === 'task'"
        type="button"
        class="go"
        :title="`${finishLabel} (⌘↩)`"
        @click="emit('close', item.status === 'open' ? 'completed' : null)"
      >
        <AppIcon v-if="item.status === 'open'" name="check" :size="18" :weight="3" />
        {{ finishLabel }}
      </button>
      <button
        type="button"
        :aria-label="whenLabel"
        :title="whenLabel"
        aria-haspopup="menu"
        :aria-expanded="menu === 'when' && !underDay"
        @click="toggleWhen(false)"
      >
        <AppIcon :name="item.inReview ? 'review' : 'calendar'" :size="20" :weight="2.1" />
      </button>
      <button
        type="button"
        aria-label="Put in a list"
        title="Put in a list"
        aria-haspopup="menu"
        :aria-expanded="menu === 'list'"
        @click="toggleMenu('list')"
      >
        <AppIcon name="list" :size="20" :weight="2.3" />
      </button>
      <button
        type="button"
        aria-label="More actions"
        title="More actions"
        aria-haspopup="menu"
        :aria-expanded="menu === 'more'"
        @click="toggleMenu('more')"
      >
        <AppIcon name="more" :size="22" :weight="3" />
      </button>
    </div>
  </section>
</template>
