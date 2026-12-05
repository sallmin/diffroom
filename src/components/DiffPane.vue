<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  DiffEditorController,
  type DiffNavState,
} from "../editor/diffEditor";
import type { ChangeRow, DiffMode, Preview } from "../lib/types";

const props = defineProps<{
  preview: Preview | null;
  row: ChangeRow | null;
  loading: boolean;
  sessionId: string | null;
  revision: number | null;
  diffMode: DiffMode;
  ignoreTrimWhitespace: boolean;
  collapseUnchanged: boolean;
  theme: "light" | "dark";
}>();

const emit = defineEmits<{
  nav: [DiffNavState];
}>();

const host = ref<HTMLElement | null>(null);
const controller = new DiffEditorController();

const headerPath = computed(() => props.row?.path ?? "");
const headerNote = computed(() => {
  if (!props.preview) return "";
  if (props.preview.kind === "text") {
    return props.preview.notes.join(" · ");
  }
  if (props.preview.kind === "metadata") {
    return props.preview.title;
  }
  return props.preview.detail;
});

const versionLabels = computed(() => {
  if (!props.preview || props.preview.kind !== "text") {
    return { left: "", right: "" };
  }
  const left =
    props.preview.left.kind === "text"
      ? props.preview.left.versionLabel
      : props.preview.left.kind === "absent"
        ? "Absent"
        : "";
  const right =
    props.preview.right.kind === "text"
      ? props.preview.right.versionLabel
      : props.preview.right.kind === "absent"
        ? "Absent"
        : "";
  return { left, right };
});

onMounted(() => {
  if (!host.value) return;
  controller.mount(host.value, {
    inline: props.diffMode === "inline",
    ignoreTrimWhitespace: props.ignoreTrimWhitespace,
    collapseUnchanged: props.collapseUnchanged,
    theme: props.theme,
  });
  controller.onNav((state) => emit("nav", state));
  syncContent();
});

onBeforeUnmount(() => {
  controller.dispose();
});

watch(
  () => [
    props.diffMode,
    props.ignoreTrimWhitespace,
    props.collapseUnchanged,
    props.theme,
  ],
  () => {
    controller.setOptions({
      inline: props.diffMode === "inline",
      ignoreTrimWhitespace: props.ignoreTrimWhitespace,
      collapseUnchanged: props.collapseUnchanged,
      theme: props.theme,
    });
  },
);

watch(
  () => [props.preview, props.row, props.sessionId, props.revision],
  () => syncContent(),
  { deep: true },
);

function syncContent(): void {
  if (
    !props.preview ||
    props.preview.kind !== "text" ||
    !props.row ||
    !props.sessionId ||
    props.revision == null
  ) {
    controller.clear();
    return;
  }
  const original =
    props.preview.left.kind === "text" ? props.preview.left.text : "";
  const modified =
    props.preview.right.kind === "text" ? props.preview.right.text : "";
  controller.setContent({
    sessionId: props.sessionId,
    rowId: props.row.id,
    revision: props.revision,
    path: props.row.path,
    original,
    modified,
  });
}

defineExpose({
  nextChange: () => controller.nextChange(),
  previousChange: () => controller.previousChange(),
  layout: () => controller.layout(),
});
</script>

<template>
  <section class="diff">
    <div class="diff-header">
      <div class="path-block">
        <div class="path">{{ headerPath || "Select a changed file" }}</div>
        <div v-if="headerNote" class="note">{{ headerNote }}</div>
      </div>
      <div v-if="preview?.kind === 'text'" class="versions">
        <span>{{ versionLabels.left || "—" }}</span>
        <span class="sep">→</span>
        <span>{{ versionLabels.right || "—" }}</span>
      </div>
    </div>

    <div v-if="loading" class="state">Loading diff…</div>
    <div
      v-else-if="preview?.kind === 'unavailable'"
      class="state unavailable"
    >
      <strong>Diff unavailable</strong>
      <p>{{ preview.detail }}</p>
    </div>
    <div v-else-if="preview?.kind === 'metadata'" class="state">
      <strong>{{ preview.title }}</strong>
      <ul>
        <li v-for="(note, index) in preview.notes" :key="index">{{ note }}</li>
      </ul>
    </div>
    <div
      ref="host"
      class="editor-host"
      :class="{ hidden: !preview || preview.kind !== 'text' }"
    />
  </section>
</template>

<style scoped>
.diff {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  flex: 1;
  background: var(--bg-code);
}

.diff-header {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  align-items: baseline;
  padding: 10px 14px;
  border-bottom: 1px solid var(--border);
  background: var(--bg-chrome);
}

.path {
  font-family: var(--font-mono);
  font-size: 13px;
}

.note {
  color: var(--text-muted);
  margin-top: 2px;
}

.versions {
  color: var(--text-muted);
  white-space: nowrap;
}

.sep {
  margin: 0 6px;
  opacity: 0.7;
}

.editor-host {
  flex: 1;
  min-height: 0;
}

.editor-host.hidden {
  display: none;
}

.state {
  padding: 32px 24px;
  color: var(--text-muted);
}

.state strong {
  color: var(--text);
}

.state ul {
  margin: 8px 0 0;
  padding-left: 18px;
}
</style>
