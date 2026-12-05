<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import type { RecentRepository } from "../lib/types";

defineProps<{
  title: string;
  body: string;
  recent: RecentRepository[];
  showRetryGit?: boolean;
  repositoryOpen?: boolean;
}>();

const emit = defineEmits<{
  open: [];
  openRecent: [string];
  retryGit: [];
}>();

async function openBadcompany(event: MouseEvent): Promise<void> {
  event.preventDefault();
  await invoke("open_external_url", { url: "https://badcompany.dev" });
}
</script>

<template>
  <div class="empty">
    <div class="panel">
      <img class="brand-mark" src="/favicon.png" width="72" height="72" alt="" />
      <h1>Diffroom</h1>
      <h2>{{ title }}</h2>
      <p>{{ body }}</p>
      <div class="actions">
        <button type="button" class="primary" @click="emit('open')">
          {{ repositoryOpen ? "Open Another Repository…" : "Open Repository…" }}
        </button>
        <button
          v-if="showRetryGit"
          type="button"
          class="secondary"
          @click="emit('retryGit')"
        >
          Retry Git
        </button>
      </div>
      <div v-if="!repositoryOpen && recent.length" class="recent">
        <h3>Recent</h3>
        <button
          v-for="item in recent"
          :key="item.path"
          type="button"
          class="recent-item"
          @click="emit('openRecent', item.path)"
        >
          <span class="label">{{ item.label }}</span>
          <span class="path">{{ item.path }}</span>
        </button>
      </div>
      <p class="credit">
        by
        <a href="https://badcompany.dev" @click="openBadcompany">badcompany</a>
      </p>
    </div>
  </div>
</template>

<style scoped>
.empty {
  flex: 1;
  display: grid;
  place-items: center;
  background:
    radial-gradient(
      1200px 500px at 20% -10%,
      color-mix(in srgb, var(--accent) 18%, transparent),
      transparent 60%
    ),
    linear-gradient(180deg, var(--bg-chrome), var(--bg-app));
}

.panel {
  width: min(520px, calc(100% - 48px));
  padding: 28px 0;
}

.brand-mark {
  display: block;
  width: 72px;
  height: 72px;
  margin-bottom: 16px;
  border-radius: 16px;
}

h1 {
  margin: 0 0 18px;
  font-size: 34px;
  font-weight: 650;
  letter-spacing: -0.03em;
}

h2 {
  margin: 0 0 8px;
  font-size: 18px;
  font-weight: 600;
}

p {
  margin: 0 0 18px;
  color: var(--text-muted);
  max-width: 42ch;
}

.actions {
  display: flex;
  gap: 8px;
  margin-bottom: 24px;
}

.primary,
.secondary,
.recent-item {
  border: 1px solid var(--border);
  border-radius: var(--radius);
  padding: 8px 12px;
  background: var(--bg-sidebar);
}

.primary {
  background: var(--bg-selected);
  border-color: transparent;
  color: #fff;
}

.recent h3 {
  margin: 0 0 8px;
  font-size: 11px;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--text-faint);
}

.recent {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.recent-item {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 2px;
  text-align: left;
}

.recent-item:hover {
  background: var(--bg-hover);
}

.label {
  font-weight: 600;
}

.path {
  color: var(--text-muted);
  font-size: 12px;
}

.credit {
  margin: 28px 0 0;
  color: var(--text-faint);
  font-size: 12px;
}

.credit a {
  color: var(--text-muted);
  text-decoration: none;
}

.credit a:hover {
  color: var(--text);
  text-decoration: underline;
}
</style>
