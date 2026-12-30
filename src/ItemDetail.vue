<script setup lang="ts">
import { nextTick, reactive, ref, watch } from "vue";
import { dateIn, type Item, type ItemEdit } from "./items";

// Keyed by item id in the parent, so the draft always belongs to one item.
const props = defineProps<{ item: Item }>();
const emit = defineEmits<{
  /** `moved` means the item may now belong to a different view. */
  save: [edit: ItemEdit, moved: boolean];
  done: [done: boolean];
  remove: [];
}>();

const draft = reactive({
  title: props.item.title,
  notes: props.item.notes,
  waitingOn: props.item.waitingOn ?? "",
  ...placement(props.item),
});
const confirmingDelete = ref(false);
const dateInput = ref<HTMLInputElement>();
const waitingOnInput = ref<HTMLInputElement>();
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

function leaveTitle() {
  if (draft.title.trim()) lastTitle = draft.title;
  else draft.title = lastTitle;
}

function setDate(date: string) {
  draft.showOn = date;
  save(true);
}

function setAlarm(time: string) {
  draft.alarmTime = time;
  save(true);
}

defineExpose({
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
    <input
      v-model="draft.title"
      class="title"
      aria-label="Title"
      @input="save(false)"
      @blur="leaveTitle"
    />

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
      <label v-if="draft.showOn">
        Alarm
        <input v-model="draft.alarmTime" type="time" @change="save(true)" />
      </label>
      <button v-if="draft.showOn && draft.alarmTime" type="button" @click="setAlarm('')">
        Clear alarm
      </button>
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
    </div>

    <textarea
      v-model="draft.notes"
      aria-label="Notes"
      placeholder="Notes"
      spellcheck="false"
      @input="save(false)"
    />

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
