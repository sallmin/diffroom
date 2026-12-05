import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  ComparisonResult,
  RepositorySummary,
} from "./types";

export async function openRepository(path: string): Promise<RepositorySummary> {
  return invoke("open_repository", { path });
}

export async function refreshRepository(
  sessionId: string,
): Promise<RepositorySummary> {
  return invoke("refresh_repository", { sessionId });
}

export async function loadComparison(
  sessionId: string,
  snapshotRevision: number,
  rowId: string,
): Promise<ComparisonResult> {
  return invoke("load_comparison", {
    sessionId,
    snapshotRevision,
    rowId,
  });
}

export async function getSettings(): Promise<AppSettings> {
  return invoke("get_settings");
}

export async function updateSettings(
  patch: Partial<AppSettings>,
): Promise<AppSettings> {
  return invoke("update_settings_cmd", { patch });
}

export async function closeRepository(sessionId: string): Promise<void> {
  return invoke("close_repository", { sessionId });
}

export async function probeGit(): Promise<string> {
  return invoke("probe_git");
}
