export type ChangeGroup = "staged" | "unstaged" | "untracked" | "conflicted";

export type ChangeStatus =
  | "added"
  | "modified"
  | "deleted"
  | "renamed"
  | "copied"
  | "typeChanged"
  | "conflicted";

export type ChangeRow = {
  id: string;
  group: ChangeGroup;
  status: ChangeStatus;
  path: string;
  previousPath?: string;
};

export type BranchInfo = {
  name: string;
  oid?: string | null;
  isDetached: boolean;
  isInitial: boolean;
  upstream?: string | null;
  ahead?: number | null;
  behind?: number | null;
};

export type RepositorySummary = {
  sessionId: string;
  root: string;
  label: string;
  branch: BranchInfo;
  snapshotRevision: number;
  rows: ChangeRow[];
};

export type Side =
  | { kind: "absent" }
  | {
      kind: "text";
      text: string;
      displayPath: string;
      versionLabel: string;
      mode?: string;
    };

export type Preview =
  | { kind: "text"; left: Side; right: Side; notes: string[] }
  | { kind: "metadata"; title: string; notes: string[] }
  | {
      kind: "unavailable";
      reason: "binary" | "tooLarge" | "encoding" | "conflict";
      detail: string;
    };

export type ComparisonResult = {
  sessionId: string;
  snapshotRevision: number;
  rowId: string;
  preview: Preview;
};

export type Appearance = "system" | "light" | "dark";
export type DiffMode = "sideBySide" | "inline";

export type RecentRepository = {
  path: string;
  label: string;
};

export type AppSettings = {
  schemaVersion: number;
  appearance: Appearance;
  diffMode: DiffMode;
  ignoreTrimWhitespace: boolean;
  collapseUnchanged: boolean;
  recentRepositories: RecentRepository[];
  gitExecutableOverride?: string | null;
};

export type AppError = {
  code: string;
  message: string;
};

export function isAppError(value: unknown): value is AppError {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    "message" in value &&
    typeof (value as AppError).code === "string" &&
    typeof (value as AppError).message === "string"
  );
}
