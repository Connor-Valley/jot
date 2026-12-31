<script setup lang="ts">
import { nextTick, ref } from "vue";
import AppIcon from "./AppIcon.vue";
import type { Profile } from "./items";

const props = defineProps<{
  profiles: Profile[];
  /** Resolves to whether it could be made. */
  createProfile: (name: string) => Promise<boolean>;
}>();
const emit = defineEmits<{
  open: [id: number];
  rename: [id: number, name: string];
  /** Deletes a profile with everything in it. */
  remove: [id: number, name: string];
}>();

/** The name being typed for a new profile, or null while there isn't one. */
const newName = ref<string | null>(null);
const newInput = ref<HTMLInputElement>();
/** The profile whose delete button was pressed, until it's confirmed. */
const deleting = ref<number | null>(null);
/** Its name has to be typed to delete it, unless it's empty. */
const typed = ref("");

async function startNew() {
  newName.value = "";
  await nextTick();
  newInput.value?.focus();
  newInput.value?.scrollIntoView({ block: "nearest" });
}

async function saveNew() {
  const name = newName.value?.trim();
  if (!name) return void (newName.value = null);
  if (await props.createProfile(name)) newName.value = null;
  // A name that's taken can still be changed.
  else newInput.value?.focus();
}

function rename(e: Event, profile: Profile) {
  const field = e.target as HTMLInputElement;
  const name = field.value.trim();
  // The new name comes back once it's saved.
  field.value = profile.name;
  if (name && name !== profile.name) emit("rename", profile.id, name);
}

function undoRename(e: KeyboardEvent, profile: Profile) {
  const field = e.target as HTMLInputElement;
  field.value = profile.name;
  field.blur();
}

async function askToDelete(id: number) {
  typed.value = "";
  deleting.value = id;
  await nextTick();
  document.querySelector<HTMLInputElement>(".confirm input")?.focus();
}

const canDelete = (profile: Profile) =>
  !profile.items || typed.value.trim().toLowerCase() === profile.name.toLowerCase();

function remove(profile: Profile) {
  if (!canDelete(profile)) return;
  deleting.value = null;
  emit("remove", profile.id, profile.name);
}

defineExpose({ startNew });
</script>

<template>
  <section>
    <h2>Profiles</h2>
    <p v-if="profiles.length < 2" class="about">
      Keep work, personal things or a project apart. Each profile has its own items, lists, sidebar, extras
      and color.
    </p>
    <ul>
      <li v-for="profile in profiles" :key="profile.id" :class="{ confirm: deleting === profile.id }">
        <form v-if="deleting === profile.id" @submit.prevent="remove(profile)">
          <p v-if="profile.items">
            Delete “{{ profile.name }}” and the {{ profile.items === 1 ? "item" : `${profile.items} items` }} in
            it? This can’t be undone. Type its name to confirm.
          </p>
          <p v-else>Delete “{{ profile.name }}”? There’s nothing in it.</p>
          <div>
            <input
              v-if="profile.items"
              v-model="typed"
              class="grow"
              :aria-label="`Type ${profile.name} to delete it`"
              :placeholder="profile.name"
              spellcheck="false"
              @keydown.esc.stop="deleting = null"
            />
            <button type="button" class="pill" @click="deleting = null">Cancel</button>
            <button type="submit" class="pill danger" :disabled="!canDelete(profile)">Delete</button>
          </div>
        </form>
        <template v-else>
          <span class="profile-dot" :data-color="profile.color" />
          <input
            class="grow"
            :value="profile.name"
            :aria-label="`Name of ${profile.name}`"
            @change="rename($event, profile)"
            @keydown.enter="($event.target as HTMLInputElement).blur()"
            @keydown.esc.stop="undoRename($event, profile)"
          />
          <span v-if="profile.open" class="hint">Open now</span>
          <template v-else>
            <button
              type="button"
              class="trash"
              :aria-label="`Delete ${profile.name}`"
              title="Delete the profile"
              @click="askToDelete(profile.id)"
            >
              <AppIcon name="trash" :size="18" :weight="2.2" />
            </button>
            <button type="button" class="pill" :aria-label="`Open ${profile.name}`" @click="emit('open', profile.id)">
              Open
            </button>
          </template>
        </template>
      </li>
      <li v-if="newName !== null">
        <span class="profile-dot" />
        <input
          ref="newInput"
          v-model="newName"
          class="grow"
          aria-label="Name of the new profile"
          placeholder="Name, such as Personal"
          @keydown.enter="saveNew"
          @keydown.esc.stop="newName = null"
          @blur="newName?.trim() || (newName = null)"
        />
        <button v-if="newName.trim()" type="button" class="pill" @click="saveNew">Add</button>
      </li>
    </ul>
    <button v-if="newName === null" type="button" class="pill new-profile" @click="startNew">
      <AppIcon name="plus" :size="14" :weight="3" /> New profile
    </button>
  </section>
</template>
