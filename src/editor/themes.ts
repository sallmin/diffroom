import type * as Monaco from "monaco-editor";

export const GRAPHITE_THEME = "diffroom-graphite";
export const IVORY_THEME = "diffroom-ivory";

export function registerDiffroomThemes(monaco: typeof Monaco): void {
  monaco.editor.defineTheme(GRAPHITE_THEME, {
    base: "vs-dark",
    inherit: true,
    rules: [
      { token: "", foreground: "E8E6E3" },
      { token: "comment", foreground: "8B909A" },
      { token: "string", foreground: "C4A882" },
      { token: "keyword", foreground: "B7A9D9" },
      { token: "number", foreground: "D0A090" },
    ],
    colors: {
      "editor.background": "#191A1D",
      "editor.foreground": "#E8E6E3",
      "editorLineNumber.foreground": "#6B6F78",
      "editorLineNumber.activeForeground": "#B0B4BC",
      "editor.selectionBackground": "#51467A88",
      "editor.inactiveSelectionBackground": "#51467A44",
      "editor.lineHighlightBackground": "#222327",
      "editorDiff.insertedTextBackground": "#2F5D3F55",
      "editorDiff.removedTextBackground": "#7A3B3B55",
      "diffEditor.insertedTextBackground": "#2F5D3F40",
      "diffEditor.removedTextBackground": "#7A3B3B40",
      "diffEditor.insertedLineBackground": "#2F5D3F28",
      "diffEditor.removedLineBackground": "#7A3B3B28",
      "scrollbarSlider.background": "#34363B88",
      "scrollbarSlider.hoverBackground": "#4A4D55AA",
    },
  });

  monaco.editor.defineTheme(IVORY_THEME, {
    base: "vs",
    inherit: true,
    rules: [
      { token: "", foreground: "222125" },
      { token: "comment", foreground: "7A766F" },
      { token: "string", foreground: "6B4F2A" },
      { token: "keyword", foreground: "373E84" },
      { token: "number", foreground: "6A3A2A" },
    ],
    colors: {
      "editor.background": "#FBF9F6",
      "editor.foreground": "#222125",
      "editorLineNumber.foreground": "#9A958C",
      "editorLineNumber.activeForeground": "#4A4742",
      "editor.selectionBackground": "#373E8444",
      "editor.inactiveSelectionBackground": "#373E8422",
      "editor.lineHighlightBackground": "#F0ECE7",
      "editorDiff.insertedTextBackground": "#2F6B3F33",
      "editorDiff.removedTextBackground": "#8A3B3B33",
      "diffEditor.insertedTextBackground": "#2F6B3F28",
      "diffEditor.removedTextBackground": "#8A3B3B28",
      "diffEditor.insertedLineBackground": "#2F6B3F18",
      "diffEditor.removedLineBackground": "#8A3B3B18",
      "scrollbarSlider.background": "#C9C2B688",
      "scrollbarSlider.hoverBackground": "#A8A094AA",
    },
  });
}
