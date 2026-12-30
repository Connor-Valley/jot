<script setup lang="ts">
import type { EditorView } from "@codemirror/view";
import { onBeforeUnmount, onMounted, ref } from "vue";
import { createEditor } from "./editor";

// `text` is only the starting text. After that the editor is the one that knows.
const props = defineProps<{ text: string }>();
const emit = defineEmits<{ change: [text: string] }>();

const host = ref<HTMLElement>();
let view: EditorView | undefined;

onMounted(() => {
  view = createEditor(host.value!, props.text, (text) => emit("change", text));
});
onBeforeUnmount(() => view?.destroy());
</script>

<template>
  <div ref="host" class="notes" />
</template>
