<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import ItemDetail from "./ItemDetail.vue";
import { api, dayLabel, VIEWS, type Item, type ItemEdit, type View } from "./items";

const view = ref<View>("today");
const items = ref<Item[]>([]);
const counts = ref<Partial<Record<View, number>>>({});
const selected = ref<Item | null>(null);
const newTitle = ref("");
const error = ref("");
const loaded = ref(false);

const current = computed(() => VIEWS.find((v) => v.id === view.value)!);

const groups = computed(() => {
  if (view.value !== "upcoming") return [{ label: "", items: items.value }];
  const byDate = new Map<string, Item[]>();
  for (const item of items.value) {
    const date = item.showOn!;
    byDate.set(date, [...(byDate.get(date) ?? []), item]);
  }
  return [...byDate].map(([date, items]) => ({ label: dayLabel(date), items }));
});

// Calls run one at a time so saves reach the database in the order they were made.
let queue = Promise.resolve();
function run(work: () => Promise<void>) {
  queue = queue.then(async () => {
    try {
      await work();
      error.value = "";
    } catch (e) {
      error.value = String(e);
    }
  });
}

async function load() {
  const target = view.value;
  const [list, totals] = await Promise.all([api.list(target), api.counts()]);
  counts.value = totals;
  if (target !== view.value) return;
  items.value = list;
  loaded.value = true;
}

const refresh = () => run(load);

function show(next: View) {
  if (next === view.value) return;
  view.value = next;
  items.value = [];
  loaded.value = false;
  selected.value = null;
  refresh();
}

function add() {
  const title = newTitle.value.trim();
  const target = view.value;
  if (!title) return;
  newTitle.value = "";
  run(async () => {
    try {
      const item = await api.create(title, target);
      if (target === view.value) selected.value = item;
    } catch (e) {
      newTitle.value ||= title;
      throw e;
    }
    await load();
  });
}

let latestSave = 0;
function save(id: number, edit: ItemEdit, moved: boolean) {
  const thisSave = ++latestSave;
  run(async () => {
    const item = await api.update(id, edit);
    // A newer edit is already queued, so don't put older values back in the editor.
    if (thisSave === latestSave && selected.value?.id === id) selected.value = item;
    if (moved) await load();
    else items.value = items.value.map((i) => (i.id === id ? item : i));
  });
}

function setDone(id: number, done: boolean) {
  run(async () => {
    const item = await api.setDone(id, done);
    if (selected.value?.id === id) selected.value = item;
    await load();
  });
}

function remove(id: number) {
  run(async () => {
    await api.remove(id);
    if (selected.value?.id === id) selected.value = null;
    await load();
  });
}

// Coming back to the window the next morning should show the new day.
let stopListening: Promise<UnlistenFn> | undefined;
onMounted(() => {
  refresh();
  window.addEventListener("focus", refresh);
  // Sent when quick capture saves an item.
  stopListening = listen("items-changed", refresh);
});
onUnmounted(() => {
  window.removeEventListener("focus", refresh);
  stopListening?.then((stop) => stop());
});
</script>

<template>
  <div class="app">
    <nav aria-label="Views">
      <button
        v-for="v in VIEWS"
        :key="v.id"
        type="button"
        :aria-current="v.id === view ? 'page' : undefined"
        @click="show(v.id)"
      >
        <span>{{ v.label }}</span>
        <span v-if="counts[v.id] && v.id !== 'done'" class="count">{{ counts[v.id] }}</span>
      </button>
    </nav>

    <main>
      <h1>{{ current.label }}</h1>
      <form v-if="view !== 'done'" @submit.prevent="add">
        <input
          v-model="newTitle"
          :aria-label="`Add to ${current.label}`"
          :placeholder="view === 'upcoming' ? 'Add for tomorrow' : `Add to ${current.label}`"
        />
      </form>
      <p v-if="error" class="error" role="alert">{{ error }}</p>

      <div class="list">
        <p v-if="loaded && !items.length" class="empty">{{ current.empty }}</p>
        <section v-for="group in groups" :key="group.label">
          <h2 v-if="group.label">{{ group.label }}</h2>
          <ul>
            <li v-for="item in group.items" :key="item.id" :class="{ selected: item.id === selected?.id }">
              <input
                v-if="item.kind === 'task'"
                type="checkbox"
                :checked="item.status === 'done'"
                :aria-label="`Complete ${item.title}`"
                @change="setDone(item.id, ($event.target as HTMLInputElement).checked)"
              />
              <span v-else class="note-mark" aria-label="Note">–</span>
              <button type="button" @click="selected = item">
                <span class="item-title">{{ item.title }}</span>
                <span v-if="item.waiting" class="meta">
                  Waiting{{ item.waitingOn ? ` on ${item.waitingOn}` : "" }}
                </span>
                <span v-if="item.overdue" class="meta overdue">Overdue from {{ dayLabel(item.showOn!) }}</span>
                <span v-else-if="item.showOn && view !== 'upcoming' && view !== 'today'" class="meta">
                  {{ dayLabel(item.showOn) }}
                </span>
              </button>
            </li>
          </ul>
        </section>
      </div>
    </main>

    <ItemDetail
      v-if="selected"
      :key="selected.id"
      :item="selected"
      @save="(edit, moved) => save(selected!.id, edit, moved)"
      @done="(done) => setDone(selected!.id, done)"
      @remove="remove(selected!.id)"
    />
    <p v-else class="detail empty">Select an item to see its notes.</p>
  </div>
</template>
