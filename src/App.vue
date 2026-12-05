<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import DiffPane from "./components/DiffPane.vue";
import EmptyState from "./components/EmptyState.vue";
import FileList from "./components/FileList.vue";
import FooterBar from "./components/FooterBar.vue";
import Toolbar from "./components/Toolbar.vue";
import { useAppearance } from "./composables/useAppearance";
import { useWorkspace } from "./composables/useWorkspace";
import type { DiffNavState } from "./editor/diffEditor";
import type { Appearance, DiffMode } from "./lib/types";

const {
  settings,
  repository,
  selectedRowId,
  selectedRow,
  preview,
  loadingPreview,
  refreshing,
  errorMessage,
  gitInfo,
  gitUnavailable,
  groupedRows,
  isClean,
  bootstrap,
  chooseRepository,
  openPath,
  refresh,
  selectRow,
  selectAdjacent,
  patchSettings,
} = useWorkspace();

const { appearance, resolvedTheme, setAppearance } = useAppearance();
const diffPane = ref<InstanceType<typeof DiffPane> | null>(null);
const nav = ref<DiffNavState>({ current: 0, total: 0 });

const diffMode = computed<DiffMode>(
  () => settings.value?.diffMode ?? "sideBySide",
);
const ignoreTrimWhitespace = computed(
  () => settings.value?.ignoreTrimWhitespace ?? true,
);
const collapseUnchanged = computed(
  () => settings.value?.collapseUnchanged ?? false,
);

const changePosition = computed(() => {
  if (loadingPreview.value) return "";
  if (!nav.value.total) return "";
  return `${nav.value.current} / ${nav.value.total}`;
});

const emptyTitle = computed(() => {
  if (gitUnavailable.value) return "Git unavailable";
  if (!repository.value) return "Review local changes";
  if (isClean.value) return "Nothing to compare";
  return "No matching files";
});

const emptyBody = computed(() => {
  if (gitUnavailable.value) {
    return (
      errorMessage.value ??
      "Install Command Line Tools with xcode-select --install, then retry."
    );
  }
  if (!repository.value) {
    return "Open a Git work tree to inspect staged, unstaged, and untracked files side by side.";
  }
  if (isClean.value) {
    return "This repository is open, but there are no staged, unstaged, or untracked changes.";
  }
  return "No files matched the current change list.";
});

const footerMessage = computed(() => {
  if (errorMessage.value) return errorMessage.value;
  if (gitInfo.value && !repository.value) return gitInfo.value;
  if (repository.value) return repository.value.root;
  return "Ready";
});

const showWorkspace = computed(
  () => !!repository.value && !isClean.value,
);

onMounted(async () => {
  await bootstrap();
  if (settings.value) setAppearance(settings.value.appearance);
  window.addEventListener("keydown", onKeydown);
  window.addEventListener("focus", onFocus);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
  window.removeEventListener("focus", onFocus);
});

watch(
  () => settings.value?.appearance,
  (value) => {
    if (value) setAppearance(value);
  },
);

function onKeydown(event: KeyboardEvent): void {
  const meta = event.metaKey || event.ctrlKey;
  if (meta && event.key.toLowerCase() === "o") {
    event.preventDefault();
    void chooseRepository();
    return;
  }
  if (meta && event.key.toLowerCase() === "r") {
    event.preventDefault();
    void refresh();
    return;
  }
  if (event.key === "ArrowDown" && !meta) {
    const target = event.target as HTMLElement | null;
    if (target && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)) {
      return;
    }
    event.preventDefault();
    selectAdjacent(1);
    return;
  }
  if (event.key === "ArrowUp" && !meta) {
    const target = event.target as HTMLElement | null;
    if (target && ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName)) {
      return;
    }
    event.preventDefault();
    selectAdjacent(-1);
    return;
  }
  if (meta && event.key === "ArrowDown") {
    event.preventDefault();
    diffPane.value?.nextChange();
    return;
  }
  if (meta && event.key === "ArrowUp") {
    event.preventDefault();
    diffPane.value?.previousChange();
  }
}

function onFocus(): void {
  if (repository.value) void refresh();
}

async function onDiffMode(mode: DiffMode): Promise<void> {
  await patchSettings({ diffMode: mode });
}

async function onAppearance(next: Appearance): Promise<void> {
  setAppearance(next);
  await patchSettings({ appearance: next });
}
</script>

<template>
  <div class="app-shell">
    <Toolbar
      :repository="repository"
      :diff-mode="diffMode"
      :appearance="appearance"
      :can-navigate="nav.total > 0"
      :refreshing="refreshing"
      :change-position="changePosition"
      :ignore-trim-whitespace="ignoreTrimWhitespace"
      :collapse-unchanged="collapseUnchanged"
      @open="chooseRepository()"
      @refresh="refresh()"
      @previous="diffPane?.previousChange()"
      @next="diffPane?.nextChange()"
      @update:diff-mode="onDiffMode"
      @update:appearance="onAppearance"
      @update:ignore-trim-whitespace="
        patchSettings({ ignoreTrimWhitespace: $event })
      "
      @update:collapse-unchanged="patchSettings({ collapseUnchanged: $event })"
    />

    <main class="main">
      <template v-if="showWorkspace && repository">
        <FileList
          :groups="groupedRows"
          :selected-row-id="selectedRowId"
          @select="selectRow($event)"
        />
        <DiffPane
          ref="diffPane"
          :preview="preview"
          :row="selectedRow"
          :loading="loadingPreview"
          :session-id="repository.sessionId"
          :revision="repository.snapshotRevision"
          :diff-mode="diffMode"
          :ignore-trim-whitespace="ignoreTrimWhitespace"
          :collapse-unchanged="collapseUnchanged"
          :theme="resolvedTheme"
          @nav="nav = $event"
        />
      </template>
      <EmptyState
        v-else
        :title="emptyTitle"
        :body="emptyBody"
        :recent="settings?.recentRepositories ?? []"
        :show-retry-git="gitUnavailable"
        :repository-open="!!repository"
        @open="chooseRepository()"
        @open-recent="openPath($event)"
        @retry-git="bootstrap()"
      />
    </main>

    <FooterBar
      :message="footerMessage"
      shortcuts="⌘O Open · ⌘R Refresh · ↑↓ Files · ⌘↑↓ Changes"
    />
  </div>
</template>

<style scoped>
.app-shell {
  height: 100%;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.main {
  flex: 1;
  display: flex;
  min-height: 0;
  min-width: 0;
}
</style>
