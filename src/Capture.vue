<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from "vue";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import AppIcon from "./AppIcon.vue";
import CatFace from "./CatFace.vue";
import { api, type Day } from "./items";
import NotesEditor from "./NotesEditor.vue";
import PopMenu, { type MenuItem } from "./PopMenu.vue";

// The window is see-through around the box, for the ears above it and its shadow.
// With the box alone, it matches the window's starting size in capture.rs.
const WIDTH = 608;
const EARS = 40;
const SHADOW = 40;
const BOX = 114;
const BOX_WITH_NOTES = 260;
/** How far the open menu reaches below the box, with its own shadow. */
const MENU = 146;

const DAYS: { day: Day | null; label: string }[] = [
  { day: null, label: "Inbox" },
  { day: "today", label: "Today" },
  { day: "tomorrow", label: "Tomorrow" },
];

const title = ref("");
const notes = ref("");
const day = ref<Day | null>(null);
const showNotes = ref(false);
const menuOpen = ref(false);
const boxHeight = computed(() => (showNotes.value ? BOX_WITH_NOTES : BOX));
const error = ref("");
const saving = ref(false);
const titleInput = ref<HTMLInputElement>();
const notesEditor = ref<InstanceType<typeof NotesEditor>>();
/** Changes when notes are replaced from outside the editor, to start it over with them. */
const notesKey = ref(0);

async function setNotesShown(shown: boolean) {
  if (showNotes.value === shown) return;
  showNotes.value = shown;
  await fitWindow();
}

async function setMenuOpen(open: boolean) {
  if (menuOpen.value === open) return;
  menuOpen.value = open;
  await fitWindow();
}

function fitWindow() {
  const height = EARS + boxHeight.value + (menuOpen.value ? MENU : SHADOW);
  return getCurrentWindow().setSize(new LogicalSize(WIDTH, height));
}

const dayMenu = computed<MenuItem[][]>(() => [
  DAYS.map((d, i) => ({
    label: d.label,
    hint: `⌘${i + 1}`,
    checked: day.value === d.day,
    run: () => pickDay(d.day),
  })),
]);

function pickDay(picked: Day | null) {
  day.value = picked;
  setMenuOpen(false);
  if (showNotes.value) notesEditor.value?.focus();
  else titleInput.value?.focus();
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
  await setMenuOpen(false);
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
    const picked = DAYS[Number(e.key) - 1].day;
    if (menuOpen.value) pickDay(picked);
    else day.value = picked;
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
  setMenuOpen(false);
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
  <div class="capture-window">
    <div class="ears"><CatFace /></div>
    <div class="capture-box" :style="{ height: `${boxHeight}px` }">
      <input
        ref="titleInput"
        v-model="title"
        class="capture-title"
        aria-label="Title"
        placeholder="What’s on your mind?"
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
          type="button"
          class="pill"
          aria-haspopup="menu"
          :aria-expanded="menuOpen"
          @click="setMenuOpen(!menuOpen)"
        >
          {{ DAYS.find((d) => d.day === day)!.label }} <AppIcon name="down" :size="14" :weight="3" />
        </button>
        <span class="grow" />
        <span v-if="error" class="danger" role="alert" :title="error">{{ error }}</span>
        <span v-else class="hint">⇧↩ {{ showNotes ? "new line" : "notes" }}</span>
        <button type="button" class="go" title="Save (↩)" @click="save">Save</button>
      </div>
      <PopMenu v-if="menuOpen" class="below-pill" label="Where it goes" :groups="dayMenu" @close="setMenuOpen(false)" />
    </div>
  </div>
</template>
