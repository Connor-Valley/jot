<script lang="ts">
export interface MenuItem {
  label: string;
  /** Shown on the right, such as a shortcut key. */
  hint?: string;
  /** Marks the current choice, in a menu that picks one of several. */
  checked?: boolean;
  /** Shows a dot in a profile's color. */
  color?: string;
  disabled?: boolean;
  danger?: boolean;
  run: () => void;
}
</script>

<script setup lang="ts">
import { onMounted, ref } from "vue";

defineOptions({ inheritAttrs: false });
defineProps<{ label: string; groups: MenuItem[][] }>();
const emit = defineEmits<{ close: [] }>();

const menu = ref<HTMLElement>();
const opener = document.activeElement as HTMLElement | null;

const buttons = () => [...menu.value!.querySelectorAll<HTMLElement>("button:not(:disabled)")];

function dismiss() {
  emit("close");
  opener?.focus();
}

function choose(item: MenuItem) {
  emit("close");
  item.run();
}

function onKeydown(e: KeyboardEvent) {
  const by = { ArrowDown: 1, ArrowUp: -1 }[e.key];
  if (by) {
    const all = buttons();
    const from = all.indexOf(document.activeElement as HTMLElement);
    all[from < 0 && by < 0 ? all.length - 1 : (from + by + all.length) % all.length]?.focus();
  } else if (e.key === "Escape" || e.key === "Tab") dismiss();
  else return; // Shortcut keys work with the menu open.
  // Otherwise the same key would also move through the list or discard a draft.
  e.preventDefault();
  e.stopPropagation();
}

onMounted(() => buttons()[0]?.focus());
</script>

<template>
  <!-- A click anywhere else only closes the menu. -->
  <div class="veil" @click="emit('close')" />
  <div ref="menu" v-bind="$attrs" class="menu" role="menu" :aria-label="label" tabindex="-1" @keydown="onKeydown">
    <div v-for="(group, i) in groups" :key="i" class="menu-group" role="group">
      <button
        v-for="(item, j) in group"
        :key="j"
        type="button"
        :role="item.checked === undefined ? 'menuitem' : 'menuitemradio'"
        :aria-checked="item.checked"
        :disabled="item.disabled"
        :class="{ danger: item.danger }"
        @click="choose(item)"
      >
        <span><i v-if="item.color" class="profile-dot" :data-color="item.color" />{{ item.label }}</span>
        <kbd v-if="item.hint">{{ item.hint }}</kbd>
      </button>
    </div>
  </div>
</template>
