import * as monaco from "monaco-editor";
import { languageFromPath } from "./language";
import {
  GRAPHITE_THEME,
  IVORY_THEME,
  registerDiffroomThemes,
} from "./themes";
import { configureMonacoWorkers } from "./workers";

export type DiffEditorOptions = {
  inline: boolean;
  ignoreTrimWhitespace: boolean;
  collapseUnchanged: boolean;
  theme: "light" | "dark";
};

export type DiffNavState = {
  current: number;
  total: number;
};

type OwnedModels = {
  original: monaco.editor.ITextModel;
  modified: monaco.editor.ITextModel;
};

let themesRegistered = false;

export class DiffEditorController {
  private editor: monaco.editor.IStandaloneDiffEditor | null = null;
  private models: OwnedModels | null = null;
  private disposables: monaco.IDisposable[] = [];
  private navListeners = new Set<(state: DiffNavState) => void>();
  private options: DiffEditorOptions = {
    inline: false,
    ignoreTrimWhitespace: true,
    collapseUnchanged: false,
    theme: "dark",
  };

  mount(container: HTMLElement, options: DiffEditorOptions): void {
    configureMonacoWorkers();
    if (!themesRegistered) {
      registerDiffroomThemes(monaco);
      themesRegistered = true;
    }
    this.options = options;
    this.editor = monaco.editor.createDiffEditor(container, {
      automaticLayout: true,
      readOnly: true,
      originalEditable: false,
      renderSideBySide: !options.inline,
      ignoreTrimWhitespace: options.ignoreTrimWhitespace,
      renderMarginRevertIcon: false,
      renderGutterMenu: false,
      minimap: { enabled: false },
      scrollBeyondLastLine: false,
      fontSize: 13,
      lineHeight: 20,
      fontFamily:
        "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace",
      theme: options.theme === "dark" ? GRAPHITE_THEME : IVORY_THEME,
      hideUnchangedRegions: options.collapseUnchanged
        ? {
            enabled: true,
            contextLineCount: 3,
            minimumLineCount: 3,
            revealLineCount: 3,
          }
        : { enabled: false },
    });

    this.disposables.push(
      this.editor.onDidUpdateDiff(() => this.emitNav()),
    );
  }

  setOptions(partial: Partial<DiffEditorOptions>): void {
    this.options = { ...this.options, ...partial };
    if (!this.editor) return;
    this.editor.updateOptions({
      renderSideBySide: !this.options.inline,
      ignoreTrimWhitespace: this.options.ignoreTrimWhitespace,
      hideUnchangedRegions: this.options.collapseUnchanged
        ? {
            enabled: true,
            contextLineCount: 3,
            minimumLineCount: 3,
            revealLineCount: 3,
          }
        : { enabled: false },
    });
    monaco.editor.setTheme(
      this.options.theme === "dark" ? GRAPHITE_THEME : IVORY_THEME,
    );
    this.emitNav();
  }

  setContent(input: {
    sessionId: string;
    rowId: string;
    revision: number;
    path: string;
    original: string;
    modified: string;
    originalPath?: string;
    modifiedPath?: string;
  }): void {
    if (!this.editor) return;
    const language = languageFromPath(input.path);
    const originalUri = monaco.Uri.parse(
      `diffroom://original/${input.sessionId}/${input.revision}/${encodeURIComponent(input.rowId)}`,
    );
    const modifiedUri = monaco.Uri.parse(
      `diffroom://modified/${input.sessionId}/${input.revision}/${encodeURIComponent(input.rowId)}`,
    );

    const original =
      monaco.editor.getModel(originalUri) ??
      monaco.editor.createModel(input.original, language, originalUri);
    const modified =
      monaco.editor.getModel(modifiedUri) ??
      monaco.editor.createModel(input.modified, language, modifiedUri);

    original.setValue(input.original);
    modified.setValue(input.modified);
    monaco.editor.setModelLanguage(original, language);
    monaco.editor.setModelLanguage(modified, language);

    const previous = this.models;
    this.models = { original, modified };
    this.editor.setModel({ original, modified });
    if (previous) {
      if (previous.original !== original) previous.original.dispose();
      if (previous.modified !== modified) previous.modified.dispose();
    }
    this.emitNav();
  }

  clear(): void {
    if (!this.editor) return;
    this.editor.setModel(null);
    if (this.models) {
      this.models.original.dispose();
      this.models.modified.dispose();
      this.models = null;
    }
    this.emitNav();
  }

  nextChange(): void {
    this.editor?.goToDiff("next");
    this.emitNav();
  }

  previousChange(): void {
    this.editor?.goToDiff("previous");
    this.emitNav();
  }

  onNav(listener: (state: DiffNavState) => void): () => void {
    this.navListeners.add(listener);
    listener(this.navState());
    return () => this.navListeners.delete(listener);
  }

  layout(): void {
    this.editor?.layout();
  }

  dispose(): void {
    for (const d of this.disposables) d.dispose();
    this.disposables = [];
    this.clear();
    this.editor?.dispose();
    this.editor = null;
    this.navListeners.clear();
  }

  private navState(): DiffNavState {
    const lineChanges = this.editor?.getLineChanges() ?? [];
    return {
      current: lineChanges.length === 0 ? 0 : 1,
      total: lineChanges.length,
    };
  }

  private emitNav(): void {
    const state = this.navState();
    for (const listener of this.navListeners) listener(state);
  }
}
