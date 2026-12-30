<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";

interface DbStatus {
  schemaVersion: number;
  itemCount: number;
}

const status = ref<DbStatus | null>(null);
const error = ref("");

onMounted(async () => {
  try {
    status.value = await invoke<DbStatus>("db_status");
  } catch (e) {
    error.value = String(e);
  }
});
</script>

<template>
  <main>
    <h1>Jot</h1>
    <p v-if="error" role="alert">Database error: {{ error }}</p>
    <p v-else-if="status">
      Database ready · schema v{{ status.schemaVersion }} · {{ status.itemCount }}
      {{ status.itemCount === 1 ? "item" : "items" }}
    </p>
  </main>
</template>

<style>
:root {
  color-scheme: light dark;
  font: 14px/1.5 system-ui, sans-serif;
}

body {
  margin: 0;
}

main {
  padding: 24px;
}

h1 {
  margin: 0;
  font-size: 20px;
}
</style>
