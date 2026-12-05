<script setup lang="ts">
defineProps<{
  message: string;
  shortcuts: string;
}>();
</script>

<template>
  <footer class="footer">
    <span>{{ message }}</span>
    <span class="shortcuts">{{ shortcuts }}</span>
  </footer>
</template>

<style scoped>
.footer {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  min-height: 28px;
  padding: 5px 12px;
  border-top: 1px solid var(--border);
  background: var(--bg-chrome);
  color: var(--text-muted);
  font-size: 12px;
}

.shortcuts {
  white-space: nowrap;
}
</style>
