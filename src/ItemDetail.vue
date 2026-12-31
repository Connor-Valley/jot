<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from "vue";
import { dateIn, timeLabel, type ClosedAs, type Item, type ItemEdit } from "./items";
import NotesEditor from "./NotesEditor.vue";

// Keyed by item id in the parent, so the draft always belongs to one item.
const props = defineProps<{ item: Item; expanded: boolean }>();
const emit = defineEmits<{
  /** `moved` means the item may now belong to a different view. */
  save: [edit: ItemEdit, moved: boolean];
  /** Finishes the item, or reopens it with null. */
  close: [closedAs: ClosedAs | null];
  remove: [];
  toggleExpanded: [];
}>();

const draft = reactive({
  title: props.item.title,
  notes: props.item.notes,
  waitingOn: props.item.waitingOn ?? "",
  ...placement(props.item),
});
// The time being picked. It only becomes the item's alarm with the Set alarm button.
const alarmInput = ref(props.item.alarmTime ?? "");
const confirmingDelete = ref(false);
const dateInput = ref<HTMLInputElement>();
const dueInput = ref<HTMLInputElement>();
const alarmField = ref<HTMLInputElement>();
/** Shows a date or alarm field that is otherwise hidden, after its button. */
const pickingDate = ref(false);
const addingDue = ref(false);
const addingAlarm = ref(false);
const titleInput = ref<HTMLInputElement>();
const waitingOnInput = ref<HTMLInputElement>();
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
  };
}

// Saving can change these (a date clears "later"), but never overwrite text mid-typing.
watch(
  () => props.item,
  (item) => Object.assign(draft, placement(item)),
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
    },
    moved,
  );
}

function setNotes(notes: string) {
  draft.notes = notes;
  save(false);
}

function leaveTitle() {
  if (draft.title.trim()) lastTitle = draft.title;
  else draft.title = lastTitle;
}

/** Enter in the title goes on to the notes, unless it's picking a word from an input method. */
function onTitleEnter(e: KeyboardEvent) {
  if (e.isComposing || e.keyCode === 229) return;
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

const alarmShown = computed(() => !!alarmDay.value && (!!draft.alarmTime || addingAlarm.value));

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

function clearDate() {
  pickingDate.value = false;
  setDate("");
}

/** The Today and Tomorrow buttons already say as much for those days. */
const dateShown = computed(() => pickingDate.value || draft.showOn > dateIn(1));

async function pickDate() {
  pickingDate.value = true;
  await nextTick();
  dateInput.value?.focus();
  try {
    dateInput.value?.showPicker();
  } catch {
    // The field has focus, so the date can still be typed.
  }
}

function setLater(later: boolean) {
  draft.later = later;
  if (later) draft.showOn = "";
  save(true);
}

async function setWaiting(waiting: boolean) {
  draft.waiting = waiting;
  if (waiting && draft.showOn <= dateIn(0)) draft.showOn = "";
  save(true);
  await nextTick();
  waitingOnInput.value?.focus();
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

defineExpose({
  focusTitle() {
    titleInput.value?.focus();
  },
  pickDate,
  async editWaitingOn() {
    await nextTick();
    waitingOnInput.value?.focus();
  },
});
</script>

<template>
  <section class="detail" aria-label="Item details">
    <header>
      <input
        ref="titleInput"
        v-model="draft.title"
        class="title"
        aria-label="Title"
        placeholder="What needs doing?"
        @keydown.enter.exact="onTitleEnter"
        @input="save(false)"
        @blur="leaveTitle"
      />
      <button type="button" @click="emit('toggleExpanded')">
        {{ expanded ? "Back to tasks" : "Expand" }} <kbd>⇧⌘F</kbd>
      </button>
    </header>

    <div class="fields">
      <div class="buttons">
        <button type="button" :aria-pressed="isToday" @click="setToday">Today <kbd>T</kbd></button>
        <button type="button" :aria-pressed="draft.showOn === dateIn(1)" @click="setTomorrow">
          Tomorrow <kbd>M</kbd>
        </button>
        <button type="button" :aria-pressed="draft.later" @click="setLater(!draft.later)">
          Later <kbd>L</kbd>
        </button>
        <button v-if="!dateShown" type="button" @click="pickDate">Pick date <kbd>D</kbd></button>
        <span v-else class="field">
          <label>
            Show on
            <input ref="dateInput" :value="draft.showOn" type="date" @change="setDate(valueOf($event))" />
          </label>
          <button v-if="draft.showOn" type="button" aria-label="Clear date" @click="clearDate">×</button>
        </span>
      </div>

      <div class="buttons">
        <button type="button" :aria-pressed="draft.waiting" @click="setWaiting(!draft.waiting)">
          Waiting <kbd>W</kbd>
        </button>
        <span v-if="draft.dueOn || addingDue" class="field" :class="{ 'past-due': item.pastDue }">
          <label>
            Due
            <input ref="dueInput" v-model="draft.dueOn" type="date" @change="save(true)" />
          </label>
          <button type="button" aria-label="Clear due date" @click="clearDue">×</button>
        </span>
        <button v-else type="button" @click="addDue">Add due date</button>
        <button v-if="alarmDay && !alarmShown" type="button" @click="addAlarm">Add alarm</button>
        <label class="field">
          Type
          <select v-model="draft.kind" @change="save(true)">
            <option value="task">Task</option>
            <option value="note">Note</option>
          </select>
        </label>
      </div>

      <input
        v-if="draft.waiting"
        ref="waitingOnInput"
        v-model="draft.waitingOn"
        class="waiting-on"
        aria-label="Waiting on"
        placeholder="Waiting on…"
        @input="save(false)"
      />
      <form v-if="alarmShown" class="alarm" @submit.prevent="setAlarm(alarmInput)">
        <label>
          Alarm
          <input ref="alarmField" v-model="alarmInput" type="time" />
        </label>
        <button
          v-if="alarmInput !== draft.alarmTime || !draft.alarmTime || alarmIsOld"
          type="submit"
          :disabled="!alarmInput || hasPassed(alarmInput)"
        >
          {{ draft.alarmTime ? "Save alarm" : "Set alarm" }}
        </button>
        <button type="button" @click="clearAlarm">{{ draft.alarmTime ? "Clear alarm" : "Cancel" }}</button>
        <span class="alarm-status" role="status">{{ alarmStatus }}</span>
      </form>

      <!-- A blank item isn't saved yet, so there's nothing to finish or delete. -->
      <div v-if="item.id" class="buttons">
        <template v-if="item.kind === 'task' && item.status === 'open'">
          <button type="button" @click="emit('close', 'completed')">Complete <kbd>⌘↩</kbd></button>
          <button type="button" @click="emit('close', 'notPlanned')">Not planned <kbd>X</kbd></button>
        </template>
        <template v-else-if="item.kind === 'task'">
          <button type="button" @click="emit('close', null)">Reopen <kbd>⌘↩</kbd></button>
          <span class="hint">{{ item.closedAs === "notPlanned" ? "Not planned" : "Completed" }}</span>
        </template>
        <span class="spacer" />
        <template v-if="confirmingDelete">
          <span>Delete for good?</span>
          <button type="button" @click="confirmingDelete = false">Cancel</button>
          <button type="button" class="danger" @click="emit('remove')">Delete</button>
        </template>
        <button v-else type="button" @click="confirmingDelete = true">Delete…</button>
      </div>
    </div>

    <NotesEditor ref="notesEditor" :text="item.notes" @change="setNotes" />
  </section>
</template>
