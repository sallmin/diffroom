<script setup lang="ts">
import type { ChangeGroup, ChangeRow, ChangeStatus } from "../lib/types";

defineProps<{
  groups: Array<{ group: ChangeGroup; rows: ChangeRow[] }>;
  selectedRowId: string | null;
}>();

const emit = defineEmits<{
  select: [string];
}>();

function labelFor(group: ChangeGroup): string {
  switch (group) {
    case "staged":
      return "Staged";
    case "unstaged":
      return "Unstaged";
    case "untracked":
      return "Untracked";
    case "conflicted":
      return "Conflicted";
  }
}

function statusLetter(status: ChangeStatus): string {
  switch (status) {
    case "added":
      return "A";
    case "modified":
      return "M";
    case "deleted":
      return "D";
    case "renamed":
      return "R";
    case "copied":
      return "C";
    case "typeChanged":
      return "T";
    case "conflicted":
      return "U";
  }
}

function splitPath(path: string): { name: string; dir: string } {
  const idx = path.lastIndexOf("/");
  if (idx < 0) return { name: path, dir: "" };
  return { name: path.slice(idx + 1), dir: path.slice(0, idx) };
}
</script>

<template>
  <aside class="sidebar">
    <div v-if="groups.length === 0" class="empty">No matching files</div>
    <section v-for="section in groups" :key="section.group" class="group">
      <h2>{{ labelFor(section.group) }} · {{ section.rows.length }}</h2>
      <ul>
        <li v-for="row in section.rows" :key="row.id">
          <button
            type="button"
            class="row"
            :class="[
              `status-${row.status}`,
              { selected: row.id === selectedRowId },
            ]"
            @click="emit('select', row.id)"
          >
            <span class="letter" aria-hidden="true">{{
              statusLetter(row.status)
            }}</span>
            <span class="text">
              <span class="name">{{ splitPath(row.path).name }}</span>
              <span v-if="splitPath(row.path).dir" class="dir">{{
                splitPath(row.path).dir
              }}</span>
              <span v-if="row.previousPath" class="rename"
                >from {{ row.previousPath }}</span
              >
            </span>
          </button>
        </li>
      </ul>
    </section>
  </aside>
</template>

<style scoped>
.sidebar {
  width: var(--sidebar-width);
  min-width: 200px;
  max-width: 420px;
  resize: horizontal;
  overflow: auto;
  background: var(--bg-sidebar);
  border-right: 1px solid var(--border);
  padding: 8px 0 16px;
}

.group h2 {
  margin: 10px 12px 4px;
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  text-transform: uppercase;
  color: var(--text-faint);
}

ul {
  list-style: none;
  margin: 0;
  padding: 0;
}

.row {
  width: 100%;
  display: flex;
  gap: 8px;
  align-items: flex-start;
  text-align: left;
  border: 0;
  background: transparent;
  padding: 6px 12px;
  border-radius: 0;
}

.row:hover {
  background: var(--bg-hover);
}

.row.selected {
  background: var(--bg-selected);
  color: #fff;
}

.row.selected .dir,
.row.selected .rename,
.row.selected .letter {
  color: rgba(255, 255, 255, 0.8);
}

.letter {
  width: 1rem;
  flex: 0 0 auto;
  font-family: var(--font-mono);
  font-weight: 600;
  color: var(--text-muted);
}

.status-added .letter {
  color: var(--status-added);
}
.status-modified .letter {
  color: var(--status-modified);
}
.status-deleted .letter {
  color: var(--status-deleted);
}
.status-renamed .letter,
.status-copied .letter {
  color: var(--status-renamed);
}

.text {
  display: flex;
  flex-direction: column;
  min-width: 0;
  gap: 1px;
}

.name {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.dir,
.rename {
  color: var(--text-faint);
  font-size: 11px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.empty {
  padding: 24px 16px;
  color: var(--text-muted);
}
</style>
