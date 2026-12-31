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

/** Whether a time on the item's day is over, so an alarm then would never ring. */
function hasPassed(time: string) {
  const now = new Date();
  const clock = [now.getHours(), now.getMinutes()].map((n) => String(n).padStart(2, "0")).join(":");
  return `${draft.showOn}T${time}` <= `${dateIn(0)}T${clock}`;
}

const alarmStatus = computed(() => {
  if (alarmInput.value !== draft.alarmTime) {
    if (alarmInput.value && hasPassed(alarmInput.value)) return "That time has already passed.";
    return draft.alarmTime ? `Not saved. Still set for ${timeLabel(draft.alarmTime)}.` : "";
  }
  if (!draft.alarmTime) return "";
  const label = timeLabel(draft.alarmTime);
  return hasPassed(draft.alarmTime) ? `Alarm was at ${label}` : `✓ Alarm set for ${label}`;
});

function save(moved: boolean) {
  emit(
    "save",
    {
      ...draft,
      title: draft.title.trim() || lastTitle,
      showOn: draft.showOn || null,
      alarmTime: draft.alarmTime || null,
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

function setDate(date: string) {
  draft.showOn = date;
  save(true);
}

function setAlarm(time: string) {
  if (time && hasPassed(time)) return;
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
      <button type="button" @click="setDate(dateIn(0))">Today <kbd>T</kbd></button>
      <button type="button" @click="setDate(dateIn(1))">Tomorrow <kbd>M</kbd></button>
      <button v-if="draft.showOn" type="button" @click="setDate('')">Clear date</button>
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
      <form v-if="draft.showOn" class="alarm" @submit.prevent="setAlarm(alarmInput)">
        <label>
          Alarm
          <input v-model="alarmInput" type="time" />
        </label>
        <button
          v-if="alarmInput !== draft.alarmTime || !draft.alarmTime"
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
