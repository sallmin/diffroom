<script setup lang="ts">
import type { Appearance, DiffMode, RepositorySummary } from "../lib/types";

defineProps<{
  repository: RepositorySummary | null;
  diffMode: DiffMode;
  appearance: Appearance;
  canNavigate: boolean;
  refreshing: boolean;
  changePosition: string;
  ignoreTrimWhitespace: boolean;
  collapseUnchanged: boolean;
}>();

const emit = defineEmits<{
  open: [];
  refresh: [];
  previous: [];
  next: [];
  "update:diffMode": [DiffMode];
  "update:appearance": [Appearance];
  "update:ignoreTrimWhitespace": [boolean];
  "update:collapseUnchanged": [boolean];
}>();
</script>

<template>
  <header class="toolbar">
    <div class="left">
      <button class="btn" type="button" @click="emit('open')">Open…</button>
      <button
        class="btn"
        type="button"
        :disabled="!repository || refreshing"
        @click="emit('refresh')"
      >
        {{ refreshing ? "Refreshing…" : "Refresh" }}
      </button>
      <div v-if="repository" class="repo-meta">
        <span class="repo-name">{{ repository.label }}</span>
        <span class="branch">{{ repository.branch.name }}</span>
      </div>
      <div v-else class="repo-meta muted">No repository open</div>
    </div>

    <div class="right">
      <span v-if="changePosition" class="position">{{ changePosition }}</span>
      <div class="segmented" role="group" aria-label="Diff layout">
        <button
          type="button"
          class="seg"
          :class="{ active: diffMode === 'sideBySide' }"
          @click="emit('update:diffMode', 'sideBySide')"
        >
          Side by side
        </button>
        <button
          type="button"
          class="seg"
          :class="{ active: diffMode === 'inline' }"
          @click="emit('update:diffMode', 'inline')"
        >
          Inline
        </button>
      </div>
      <button class="btn" type="button" :disabled="!canNavigate" @click="emit('previous')">
        Previous
      </button>
      <button class="btn" type="button" :disabled="!canNavigate" @click="emit('next')">
        Next
      </button>
      <label class="check">
        <input
          type="checkbox"
          :checked="ignoreTrimWhitespace"
          @change="
            emit(
              'update:ignoreTrimWhitespace',
              ($event.target as HTMLInputElement).checked,
            )
          "
        />
        Ignore trim WS
      </label>
      <label class="check">
        <input
          type="checkbox"
          :checked="collapseUnchanged"
          @change="
            emit(
              'update:collapseUnchanged',
              ($event.target as HTMLInputElement).checked,
            )
          "
        />
        Collapse
      </label>
      <select
        class="select"
        :value="appearance"
        aria-label="Appearance"
        @change="
          emit(
            'update:appearance',
            ($event.target as HTMLSelectElement).value as Appearance,
          )
        "
      >
        <option value="system">System</option>
        <option value="light">Light</option>
        <option value="dark">Dark</option>
      </select>
    </div>
  </header>
</template>

<style scoped>
.toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  min-height: 44px;
  padding: 8px 12px;
  background: var(--bg-chrome);
  border-bottom: 1px solid var(--border);
}

.left,
.right {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.repo-meta {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
  margin-left: 4px;
}

.repo-name {
  font-weight: 600;
  white-space: nowrap;
}

.branch {
  color: var(--text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.muted {
  color: var(--text-muted);
}

.btn,
.select,
.seg {
  border: 1px solid var(--border);
  background: var(--bg-sidebar);
  border-radius: var(--radius);
  padding: 5px 10px;
}

.btn:disabled,
.seg:disabled {
  opacity: 0.45;
  cursor: default;
}

.btn:hover:not(:disabled),
.seg:hover {
  background: var(--bg-hover);
}

.segmented {
  display: inline-flex;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  overflow: hidden;
}

.seg {
  border: 0;
  border-radius: 0;
}

.seg.active {
  background: var(--bg-selected);
  color: #fff;
}

.position {
  color: var(--text-muted);
  min-width: 4.5rem;
  text-align: right;
}

.select {
  padding-right: 8px;
}

.check {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  color: var(--text-muted);
  white-space: nowrap;
}
</style>
