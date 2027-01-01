<script setup lang="ts">
import { ref } from "vue";
import AppIcon from "./AppIcon.vue";
import { dragRow, type RowDrag } from "./drag";
import { listIdOf, nameOf, usualName, type SidebarEntry, type View } from "./items";

const props = defineProps<{ entries: SidebarEntry[]; prTracking: boolean }>();
const emit = defineEmits<{
  rename: [view: View, name: string];
  show: [view: View, shown: boolean];
  /** Every view in a group that can move, in the new order. */
  arrange: [views: View[]];
  /** Deletes a list but not its items. */
  remove: [listId: number];
  prTracking: [on: boolean];
}>();

/** The list whose delete button was pressed, until it's confirmed. */
const deleting = ref<View | null>(null);
const drag = ref<(RowDrag & { view: View }) | null>(null);

/** Inbox and Today always stay as they are. */
const isFixed = (view: View) => view === "inbox" || view === "today";
const groupOf = (isList: boolean) => props.entries.filter((e) => (listIdOf(e.view) !== null) === isList);

function place(view: View, to: number) {
  const group = groupOf(listIdOf(view) !== null).map((e) => e.view);
  const others = group.filter((v) => v !== view && !isFixed(v));
  if (to < 0 || to > others.length) return;
  others.splice(to, 0, view);
  if (others.join() !== group.filter((v) => !isFixed(v)).join()) emit("arrange", others);
}

function step(view: View, by: 1 | -1) {
  const group = groupOf(listIdOf(view) !== null).filter((e) => !isFixed(e.view));
  place(view, group.findIndex((e) => e.view === view) + by);
}

const startDrag = (e: PointerEvent, view: View) => {
  if (e.button !== 0) return;
  const handlers = {
    onDrag: (to: RowDrag | null) => (drag.value = to && { ...to, view }),
    onDrop: (to: number) => place(view, to),
  };
  dragRow(e, handlers, "li:not(.fixed, .drop-line)");
};

function rename(e: Event, entry: SidebarEntry) {
  const field = e.target as HTMLInputElement;
  const name = field.value.trim();
  const isList = listIdOf(entry.view) !== null;
  // A list can't go without a name, and the usual name isn't one of your own.
  // The new name comes back once it's saved.
  field.value = nameOf(entry);
  if ((isList && !name) || name === nameOf(entry)) return;
  emit("rename", entry.view, !isList && name === usualName(entry.view) ? "" : name);
}

function undoRename(e: KeyboardEvent, entry: SidebarEntry) {
  const field = e.target as HTMLInputElement;
  field.value = nameOf(entry);
  field.blur();
}

function remove(view: View) {
  deleting.value = null;
  emit("remove", listIdOf(view)!);
}
</script>

<template>
  <div class="settings-columns">
    <div>
      <section v-for="isList in [false, true]" :key="String(isList)">
        <h2>{{ isList ? "Your lists" : "Sidebar" }}</h2>
        <p v-if="!isList" class="about">
          Drag to reorder, and click a name to change it. Hiding something keeps everything in it.
        </p>
        <p v-if="isList && !groupOf(true).length" class="about">
          None yet. Make one with the + next to Lists in the sidebar.
        </p>
        <ul>
          <li
            v-for="entry in groupOf(isList)"
            :key="entry.view"
            :class="{ fixed: isFixed(entry.view), dragging: entry.view === drag?.view, off: !entry.shown }"
          >
            <template v-if="deleting === entry.view">
              <span class="grow question">Delete “{{ nameOf(entry) }}”? What’s in it is kept.</span>
              <button type="button" class="pill" @click="deleting = null">Cancel</button>
              <button type="button" class="pill danger" @click="remove(entry.view)">Delete</button>
            </template>
            <template v-else-if="isFixed(entry.view)">
              <span class="grow">{{ nameOf(entry) }}</span>
              <span class="hint">Always shown</span>
            </template>
            <template v-else>
              <button
                type="button"
                class="grip"
                :aria-label="`Move ${nameOf(entry)}. Use the up and down arrow keys, or drag.`"
                @pointerdown="startDrag($event, entry.view)"
                @keydown.up.prevent="step(entry.view, -1)"
                @keydown.down.prevent="step(entry.view, 1)"
              >
                <AppIcon name="grip" :size="18" :weight="3" />
              </button>
              <input
                class="grow"
                :value="nameOf(entry)"
                :aria-label="`Name of ${nameOf(entry)}`"
                @change="rename($event, entry)"
                @keydown.enter="($event.target as HTMLInputElement).blur()"
                @keydown.esc.stop="undoRename($event, entry)"
              />
              <button
                v-if="isList"
                type="button"
                class="trash"
                :aria-label="`Delete ${nameOf(entry)}`"
                title="Delete the list"
                @click="deleting = entry.view"
              >
                <AppIcon name="trash" :size="18" :weight="2.2" />
              </button>
              <input
                type="checkbox"
                class="switch"
                role="switch"
                :checked="entry.shown"
                :aria-label="`Show ${nameOf(entry)} in the sidebar`"
                @change="emit('show', entry.view, ($event.target as HTMLInputElement).checked)"
              />
            </template>
          </li>
          <li
            v-if="drag && (listIdOf(drag.view) !== null) === isList"
            class="drop-line"
            aria-hidden="true"
            :style="{ top: `${drag.lineY}px` }"
          />
        </ul>
      </section>
    </div>
    <div>
      <slot />
      <section>
        <h2>Extras</h2>
        <ul>
          <li class="extra">
            <label class="grow" for="pr-tracking">
              <span class="item-title">PR tracking</span>
              <span id="pr-tracking-about" class="meta">
                Mark a task “PR open” and it waits in In review until it’s merged or needs changes. You set
                it by hand.
              </span>
            </label>
            <input
              id="pr-tracking"
              type="checkbox"
              class="switch"
              role="switch"
              aria-label="PR tracking"
              aria-describedby="pr-tracking-about"
              :checked="prTracking"
              @change="emit('prTracking', ($event.target as HTMLInputElement).checked)"
            />
          </li>
        </ul>
      </section>
      <slot name="end" />
    </div>
  </div>
</template>
