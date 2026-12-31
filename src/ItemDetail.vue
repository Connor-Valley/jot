<script setup lang="ts">
import { computed, nextTick, reactive, ref, watch } from "vue";
import { dateIn, timeLabel, type Item, type ItemEdit } from "./items";
import NotesEditor from "./NotesEditor.vue";

// Keyed by item id in the parent, so the draft always belongs to one item.
const props = defineProps<{ item: Item; expanded: boolean }>();
const emit = defineEmits<{
  /** `moved` means the item may now belong to a different view. */
  save: [edit: ItemEdit, moved: boolean];
  done: [done: boolean];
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
      title: draft.title.trim() || lastTitle,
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

function clearDue() {
  draft.dueOn = "";
  save(true);
}

function setDate(date: string) {
  draft.showOn = date;
  save(true);
}

/** Whether the alarm rang on an earlier day, so the same time can be set again. */
const alarmIsOld = computed(() => !!draft.alarmTime && draft.showOn < dateIn(0));

/** One that's already on the list keeps the day it was added. */
function setToday() {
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
  focusNotes() {
    notesEditor.value?.focus();
  },
  pickDate() {
    dateInput.value?.focus();
    try {
      dateInput.value?.showPicker();
    } catch {
      // The field has focus, so the date can still be typed.
    }
  },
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
        v-model="draft.title"
        class="title"
        aria-label="Title"
        @input="save(false)"
        @blur="leaveTitle"
      />
      <button type="button" @click="emit('toggleExpanded')">
        {{ expanded ? "Back to tasks" : "Expand" }} <kbd>⇧⌘F</kbd>
      </button>
    </header>

    <div class="fields">
      <label>
        Type
        <select v-model="draft.kind" @change="save(true)">
          <option value="task">Task</option>
          <option value="note">Note</option>
        </select>
      </label>
      <label>
        Show on <kbd>D</kbd>
        <input ref="dateInput" v-model="draft.showOn" type="date" @change="save(true)" />
      </label>
      <button type="button" @click="setToday">Today <kbd>T</kbd></button>
      <button type="button" @click="setDate(dateIn(1))">Tomorrow <kbd>M</kbd></button>
      <button v-if="draft.showOn" type="button" @click="setDate('')">Clear date</button>
      <label :class="{ 'past-due': item.pastDue }">
        Due
        <input v-model="draft.dueOn" type="date" @change="save(true)" />
      </label>
      <button v-if="draft.dueOn" type="button" @click="clearDue">Clear due date</button>
      <label><input v-model="draft.later" type="checkbox" @change="save(true)" /> Later <kbd>L</kbd></label>
      <label><input v-model="draft.waiting" type="checkbox" @change="save(true)" /> Waiting <kbd>W</kbd></label>
      <input
        v-if="draft.waiting"
        ref="waitingOnInput"
        v-model="draft.waitingOn"
        class="waiting-on"
        aria-label="Waiting on"
        placeholder="Waiting on…"
        @input="save(false)"
      />
      <form v-if="alarmDay" class="alarm" @submit.prevent="setAlarm(alarmInput)">
        <label>
          Alarm
          <input v-model="alarmInput" type="time" />
        </label>
        <button
          v-if="alarmInput !== draft.alarmTime || !draft.alarmTime || alarmIsOld"
          type="submit"
          :disabled="!alarmInput || hasPassed(alarmInput)"
        >
          {{ draft.alarmTime ? "Save alarm" : "Set alarm" }}
        </button>
        <button v-if="draft.alarmTime" type="button" @click="setAlarm('')">Clear alarm</button>
        <span class="alarm-status" role="status">{{ alarmStatus }}</span>
      </form>
    </div>

    <NotesEditor ref="notesEditor" :text="item.notes" @change="setNotes" />

    <footer>
      <button
        v-if="item.kind === 'task'"
        type="button"
        @click="emit('done', item.status === 'open')"
      >
        {{ item.status === "open" ? "Complete" : "Reopen" }} <kbd>⌘↩</kbd>
      </button>
      <span class="spacer" />
      <template v-if="confirmingDelete">
        <span>Delete for good?</span>
        <button type="button" @click="confirmingDelete = false">Cancel</button>
        <button type="button" class="danger" @click="emit('remove')">Delete</button>
      </template>
      <button v-else type="button" @click="confirmingDelete = true">Delete…</button>
    </footer>
  </section>
</template>
