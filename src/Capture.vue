<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from "vue";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import AppIcon from "./AppIcon.vue";
import CatFace from "./CatFace.vue";
import { api, listIdOf, nameOf, type Day } from "./items";
import NotesEditor from "./NotesEditor.vue";
import PopMenu, { type MenuItem } from "./PopMenu.vue";

// The window is see-through around the box, for the ears above it and its shadow.
// With the box alone, it matches the window's starting size in capture.rs.
const WIDTH = 608;
const EARS = 40;
const SHADOW = 40;
const BOX = 114;
const BOX_WITH_NOTES = 260;
/** The menu's rows and the space around them. It scrolls if it would be taller than this. */
const MENU_ROW = 33;
const MENU_PADDING = 16;
const MENU_GAP = 14;
const MENU_MAX = 330;
/** The menu starts this far above the bottom of the box. */
const MENU_OVERLAP = 10;

/** Somewhere an item can go: a day, one of the user's lists, or Inbox without either. */
interface Place {
  label: string;
  day: Day | null;
  listId: number | null;
}
const DAYS: Place[] = [
  { label: "Inbox", day: null, listId: null },
  { label: "Today", day: "today", listId: null },
  { label: "Tomorrow", day: "tomorrow", listId: null },
];

const title = ref("");
const notes = ref("");
const lists = ref<Place[]>([]);
const places = computed(() => [...DAYS, ...lists.value]);
const place = ref(DAYS[0]);
const showNotes = ref(false);
const menuOpen = ref(false);
const menuHeight = computed(() => {
  const rows = places.value.length * MENU_ROW + MENU_PADDING + (lists.value.length ? MENU_GAP : 0);
  return Math.min(rows, MENU_MAX);
});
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
  const height = EARS + boxHeight.value + SHADOW + (menuOpen.value ? menuHeight.value - MENU_OVERLAP : 0);
  return getCurrentWindow().setSize(new LogicalSize(WIDTH, height));
}

const isPicked = (p: Place) => p.day === place.value.day && p.listId === place.value.listId;

const placeMenu = computed<MenuItem[][]>(() => {
  const all = places.value.map((p, i) => ({
    label: p.label,
    hint: i < 9 ? `⌘${i + 1}` : "",
    checked: isPicked(p),
    run: () => pick(p),
  }));
  return [all.slice(0, DAYS.length), all.slice(DAYS.length)].filter((group) => group.length);
});

function pick(picked: Place) {
  place.value = picked;
  setMenuOpen(false);
  if (showNotes.value) notesEditor.value?.focus();
  else titleInput.value?.focus();
}

/** The lists in the sidebar, which may have changed since the window was last open. */
async function loadLists() {
  try {
    const entries = await api.sidebar();
    lists.value = entries
      .filter((e) => e.shown && listIdOf(e.view) !== null)
      .map((e) => ({ label: nameOf(e), day: null, listId: listIdOf(e.view) }));
    // Also picks up a new name, or goes back to Inbox if the list is gone.
    place.value = places.value.find(isPicked) ?? DAYS[0];
  } catch (e) {
    error.value = String(e);
  }
}

async function openNotes() {
  await setNotesShown(true);
  await nextTick();
  notesEditor.value?.focus();
}

async function close() {
  title.value = "";
  notes.value = "";
  place.value = DAYS[0];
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
      await api.capture(title.value, notes.value, place.value.day, place.value.listId);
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
  } else if (e.metaKey && /^[1-9]$/.test(e.key)) {
    e.preventDefault();
    const picked = places.value[Number(e.key) - 1];
    if (!picked) return;
    if (menuOpen.value) pick(picked);
    else place.value = picked;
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
  loadLists();
  setMenuOpen(false);
  if (!inNotes(document.activeElement)) titleInput.value?.focus();
}

onMounted(() => {
  loadLists();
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
          <span class="name">{{ place.label }}</span> <AppIcon name="down" :size="14" :weight="3" />
        </button>
        <span class="grow" />
        <span v-if="error" class="danger" role="alert" :title="error">{{ error }}</span>
        <span v-else class="hint">⇧↩ {{ showNotes ? "new line" : "notes" }}</span>
        <button type="button" class="go" title="Save (↩)" @click="save">Save</button>
      </div>
      <PopMenu
        v-if="menuOpen"
        class="below-pill"
        label="Where it goes"
        :style="{ maxHeight: `${menuHeight}px` }"
        :groups="placeMenu"
        @close="setMenuOpen(false)"
      />
    </div>
  </div>
</template>
