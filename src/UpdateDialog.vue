<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { webAddress, type NewVersion } from "./items";
import { noteBlocks } from "./releaseNotes";

const props = defineProps<{ update: NewVersion; installing: boolean; error: string }>();
const emit = defineEmits<{ install: []; close: [] }>();

const dialog = ref<HTMLDialogElement>();
const blocks = computed(() => noteBlocks(props.update.notes ?? ""));
onMounted(() => dialog.value?.showModal());

function open(link: string) {
  const address = webAddress(link);
  if (address) openUrl(address).catch(() => {});
}
</script>

<template>
  <!-- Outside the page, so nothing there styles it. -->
  <Teleport to="body">
    <!-- Once it's installing, there's no going back to what was open. -->
    <dialog
      ref="dialog"
      class="update-dialog"
      aria-labelledby="update-title"
      @cancel.prevent="installing || emit('close')"
      @keydown.esc.prevent="installing || emit('close')"
    >
      <h2 id="update-title">Jot {{ update.version }} is ready</h2>
      <p class="about">You have {{ update.current }}. Your notes stay as they are.</p>
      <div v-if="blocks.length" class="release-notes" tabindex="0" aria-label="What’s new">
        <component :is="block.tag" v-for="(block, i) in blocks" :key="i" :class="{ bullet: block.bullet }">
          <template v-for="(part, j) in block.parts" :key="j">
            <b v-if="part.bold">{{ part.text }}</b>
            <code v-else-if="part.code">{{ part.text }}</code>
            <button v-else-if="part.link" type="button" class="link" @click="open(part.link)">{{ part.text }}</button>
            <template v-else>{{ part.text }}</template>
          </template>
        </component>
      </div>
      <p v-if="error" class="error" role="alert">{{ error }}</p>
      <div class="choices">
        <button type="button" class="pill" :disabled="installing" @click="emit('close')">Later</button>
        <button type="button" class="go" autofocus :disabled="installing" @click="emit('install')">
          {{ installing ? "Installing…" : "Install and restart" }}
        </button>
      </div>
    </dialog>
  </Teleport>
</template>
