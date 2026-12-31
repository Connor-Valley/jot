<script setup lang="ts">
import type { EditorView } from "@codemirror/view";
import { onBeforeUnmount, onMounted, ref } from "vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { createEditor } from "./editor";

// `text` is only the starting text. After that the editor is the one that knows.
const props = defineProps<{ text: string; enterSaves?: boolean; coveredBelow?: number }>();
const emit = defineEmits<{ change: [text: string] }>();

const host = ref<HTMLElement>();
let view: EditorView | undefined;

onMounted(() => {
  view = createEditor(host.value!, props.text, {
    onChange: (text) => emit("change", text),
    onOpenLink: (url) => openUrl(url).catch((e) => console.error("couldn't open the link:", e)),
    enterSaves: props.enterSaves,
    coveredBelow: props.coveredBelow,
  });
});
onBeforeUnmount(() => view?.destroy());

defineExpose({
  /** Puts the cursor at the end of the text. */
  focus() {
    view?.dispatch({ selection: { anchor: view.state.doc.length }, scrollIntoView: true });
    view?.focus();
  },
});
</script>

<template>
  <div ref="host" class="notes" />
</template>
