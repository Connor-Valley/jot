<script setup lang="ts">
import { getVersion } from "@tauri-apps/api/app";
import { ref } from "vue";
import { api, type NewVersion } from "./items";

defineProps<{ update: NewVersion | null }>();
const emit = defineEmits<{ found: [update: NewVersion]; show: [] }>();

const version = ref("");
getVersion().then((v) => (version.value = v));
const checking = ref(false);
/** What the last check said. */
const result = ref("");

async function check() {
  checking.value = true;
  result.value = "";
  try {
    const found = await api.checkForUpdate();
    if (found) emit("found", found);
    else result.value = "You have the latest version.";
  } catch (e) {
    result.value = String(e);
  } finally {
    checking.value = false;
  }
}
</script>

<template>
  <section>
    <h2>Updates</h2>
    <ul>
      <li class="extra">
        <span class="grow">
          <span class="item-title">Jot {{ version }}</span>
          <span class="meta" role="status">
            {{ update ? `Jot ${update.version} is ready to install.` : result || "Jot looks for new versions by itself." }}
          </span>
        </span>
        <button v-if="update" type="button" class="pill" @click="emit('show')">See what’s new</button>
        <button v-else type="button" class="pill" :disabled="checking" @click="check">
          {{ checking ? "Checking…" : "Check for updates" }}
        </button>
      </li>
    </ul>
  </section>
</template>
