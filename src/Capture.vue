<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from "vue";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, type Day } from "./items";
import NotesEditor from "./NotesEditor.vue";

// Matches the window's starting size in capture.rs.
const WIDTH = 560;
const HEIGHT = 96;
const HEIGHT_WITH_NOTES = 240;

const DAYS: { day: Day | null; label: string }[] = [
  { day: null, label: "Inbox" },
  { day: "today", label: "Today" },
  { day: "tomorrow", label: "Tomorrow" },
];

const title = ref("");
const notes = ref("");
const day = ref<Day | null>(null);
const showNotes = ref(false);
const error = ref("");
const saving = ref(false);
const titleInput = ref<HTMLInputElement>();
const notesEditor = ref<InstanceType<typeof NotesEditor>>();
/** Changes when notes are replaced from outside the editor, to start it over with them. */
const notesKey = ref(0);

async function setNotesShown(shown: boolean) {
  if (showNotes.value === shown) return;
  showNotes.value = shown;
  await getCurrentWindow().setSize(new LogicalSize(WIDTH, shown ? HEIGHT_WITH_NOTES : HEIGHT));
}

async function openNotes() {
  await setNotesShown(true);
  await nextTick();
  notesEditor.value?.focus();
}

async function close() {
  title.value = "";
  notes.value = "";
  day.value = null;
  error.value = "";
  await setNotesShown(false);
  titleInput.value?.focus();
  await api.hideCapture();
}

async function save() {
  if (saving.value) return;
  saving.value = true;
  try {
    // An empty capture is just a way out.
    if (title.value.trim() || notes.value.trim()) {
      await api.capture(title.value, notes.value, day.value);
    }
    await close();
  } catch (e) {
    error.value = String(e);
  } finally {
    saving.value = false;
  }
}

function onKeydown(e: KeyboardEvent) {
  // Enter and Escape belong to the input method while it is composing text.
  if (e.isComposing || e.keyCode === 229) return;
  if (e.key === "Escape") {
    e.preventDefault();
    close();
  } else if (e.metaKey && ["1", "2", "3"].includes(e.key)) {
    e.preventDefault();
    day.value = DAYS[Number(e.key) - 1].day;
  } else if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement)) {
    if (!e.shiftKey) {
      e.preventDefault();
      save();
    } else if (!inNotes(e.target)) {
      e.preventDefault();
      openNotes();
    }
  }
}

const inNotes = (target: EventTarget | null) => !!(target as HTMLElement | null)?.closest?.(".notes");

/** The first pasted line is the title and the rest becomes notes, exactly as copied. */
function onPasteTitle(e: ClipboardEvent) {
  const text = e.clipboardData?.getData("text/plain").replace(/\r\n?/g, "\n") ?? "";
  const lineEnd = text.trimEnd().indexOf("\n");
  if (title.value || lineEnd < 0) return;
  e.preventDefault();
  title.value = text.slice(0, lineEnd);
  notes.value = text.slice(lineEnd + 1) + notes.value;
  notesKey.value++;
  openNotes();
}

function onFocus() {
  if (!inNotes(document.activeElement)) titleInput.value?.focus();
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("focus", onFocus);
});
onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("focus", onFocus);
});
</script>

<template>
  <div class="capture-box">
    <input
      ref="titleInput"
      v-model="title"
      class="capture-title"
      aria-label="Title"
      placeholder="What's on your mind?"
      autofocus
      @paste="onPasteTitle"
    />
    <NotesEditor
      v-if="showNotes"
      ref="notesEditor"
      :key="notesKey"
      :text="notes"
      enter-saves
      @change="notes = $event"
    />
    <div class="capture-bar">
      <button
        v-for="(d, i) in DAYS"
        :key="d.label"
        type="button"
        :aria-pressed="day === d.day"
        @click="day = d.day"
      >
        {{ d.label }} <kbd>⌘{{ i + 1 }}</kbd>
      </button>
      <span class="spacer" />
      <span v-if="error" class="danger" role="alert">{{ error }}</span>
      <span v-else class="hint">⇧↩ {{ showNotes ? "new line" : "notes" }} · ↩ save</span>
    </div>
  </div>
</template>
