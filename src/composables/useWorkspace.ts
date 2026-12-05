import { computed, ref, shallowRef } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import {
  closeRepository,
  getSettings,
  loadComparison,
  openRepository,
  probeGit,
  refreshRepository,
  updateSettings,
} from "../lib/ipc";
import {
  isAppError,
  type AppSettings,
  type ChangeGroup,
  type ChangeRow,
  type ComparisonResult,
  type Preview,
  type RepositorySummary,
} from "../lib/types";

const GROUP_ORDER: ChangeGroup[] = [
  "conflicted",
  "staged",
  "unstaged",
  "untracked",
];

export function useWorkspace() {
  const settings = ref<AppSettings | null>(null);
  const repository = shallowRef<RepositorySummary | null>(null);
  const selectedRowId = ref<string | null>(null);
  const preview = shallowRef<Preview | null>(null);
  const loadingPreview = ref(false);
  const refreshing = ref(false);
  const busyOpen = ref(false);
  const errorMessage = ref<string | null>(null);
  const gitInfo = ref<string | null>(null);
  const gitUnavailable = ref(false);
  let requestSeq = 0;
  let activeSessionId: string | null = null;

  const selectedRow = computed(() => {
    if (!repository.value || !selectedRowId.value) return null;
    return (
      repository.value.rows.find((row) => row.id === selectedRowId.value) ??
      null
    );
  });

  const groupedRows = computed(() => {
    const groups: Record<ChangeGroup, ChangeRow[]> = {
      conflicted: [],
      staged: [],
      unstaged: [],
      untracked: [],
    };
    for (const row of repository.value?.rows ?? []) {
      groups[row.group].push(row);
    }
    return GROUP_ORDER.filter((group) => groups[group].length > 0).map(
      (group) => ({
        group,
        rows: groups[group],
      }),
    );
  });

  const isClean = computed(
    () => !!repository.value && repository.value.rows.length === 0,
  );

  async function bootstrap(): Promise<void> {
    try {
      settings.value = await getSettings();
      gitInfo.value = await probeGit();
      gitUnavailable.value = false;
    } catch (error) {
      gitUnavailable.value = true;
      errorMessage.value = toMessage(error);
    }
  }

  async function chooseRepository(): Promise<void> {
    errorMessage.value = null;
    const selected = await open({
      directory: true,
      multiple: false,
      title: "Open Git Repository",
    });
    if (selected === null) return;
    const path = Array.isArray(selected) ? selected[0] : selected;
    await openPath(path);
  }

  async function openPath(path: string): Promise<void> {
    busyOpen.value = true;
    errorMessage.value = null;
    try {
      if (activeSessionId) {
        await closeRepository(activeSessionId).catch(() => undefined);
      }
      const summary = await openRepository(path);
      activeSessionId = summary.sessionId;
      repository.value = summary;
      settings.value = await getSettings();
      await selectDefaultRow(summary);
    } catch (error) {
      errorMessage.value = toMessage(error);
    } finally {
      busyOpen.value = false;
    }
  }

  async function refresh(): Promise<void> {
    if (!repository.value) return;
    refreshing.value = true;
    errorMessage.value = null;
    const previousId = selectedRowId.value;
    try {
      const summary = await refreshRepository(repository.value.sessionId);
      repository.value = summary;
      if (previousId && summary.rows.some((row) => row.id === previousId)) {
        await selectRow(previousId, true);
      } else {
        await selectDefaultRow(summary);
      }
    } catch (error) {
      errorMessage.value = toMessage(error);
    } finally {
      refreshing.value = false;
    }
  }

  async function selectDefaultRow(summary: RepositorySummary): Promise<void> {
    if (summary.rows.length === 0) {
      selectedRowId.value = null;
      preview.value = null;
      return;
    }
    const preferred =
      summary.rows.find((row) => row.group === "unstaged") ??
      summary.rows.find((row) => row.group === "staged") ??
      summary.rows[0];
    await selectRow(preferred.id);
  }

  async function selectRow(
    rowId: string,
    forceReload = false,
  ): Promise<void> {
    if (!repository.value) return;
    if (!forceReload && selectedRowId.value === rowId && preview.value) {
      return;
    }
    selectedRowId.value = rowId;
    loadingPreview.value = true;
    const seq = ++requestSeq;
    const sessionId = repository.value.sessionId;
    const revision = repository.value.snapshotRevision;
    try {
      const result: ComparisonResult = await loadComparison(
        sessionId,
        revision,
        rowId,
      );
      if (
        seq !== requestSeq ||
        repository.value?.sessionId !== result.sessionId ||
        repository.value?.snapshotRevision !== result.snapshotRevision ||
        selectedRowId.value !== result.rowId
      ) {
        return;
      }
      preview.value = result.preview;
    } catch (error) {
      if (seq !== requestSeq) return;
      preview.value = null;
      errorMessage.value = toMessage(error);
    } finally {
      if (seq === requestSeq) loadingPreview.value = false;
    }
  }

  async function patchSettings(
    patch: Partial<AppSettings>,
  ): Promise<void> {
    settings.value = await updateSettings(patch);
  }

  function selectAdjacent(delta: number): void {
    const rows = repository.value?.rows ?? [];
    if (rows.length === 0) return;
    const currentIndex = rows.findIndex((row) => row.id === selectedRowId.value);
    const nextIndex =
      currentIndex < 0
        ? 0
        : Math.min(rows.length - 1, Math.max(0, currentIndex + delta));
    void selectRow(rows[nextIndex].id);
  }

  return {
    settings,
    repository,
    selectedRowId,
    selectedRow,
    preview,
    loadingPreview,
    refreshing,
    busyOpen,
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
  };
}

function toMessage(error: unknown): string {
  if (isAppError(error)) return error.message;
  if (error instanceof Error) return error.message;
  if (typeof error === "string") return error;
  try {
    const parsed = typeof error === "object" ? error : JSON.parse(String(error));
    if (isAppError(parsed)) return parsed.message;
  } catch {
    // ignore
  }
  return "Something went wrong.";
}
