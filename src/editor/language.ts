export function languageFromPath(path: string): string {
  const lower = path.toLowerCase();
  const ext = lower.includes(".") ? lower.slice(lower.lastIndexOf(".") + 1) : "";
  switch (ext) {
    case "ts":
    case "mts":
    case "cts":
      return "typescript";
    case "tsx":
      return "typescript";
    case "js":
    case "mjs":
    case "cjs":
      return "javascript";
    case "jsx":
      return "javascript";
    case "json":
      return "json";
    case "css":
      return "css";
    case "scss":
      return "scss";
    case "less":
      return "less";
    case "html":
    case "htm":
    case "blade.php":
      return "html";
    case "php":
      return "php";
    case "md":
    case "markdown":
      return "markdown";
    case "sql":
      return "sql";
    case "rs":
      return "rust";
    case "py":
      return "python";
    case "yml":
    case "yaml":
      return "yaml";
    case "toml":
      return "ini";
    case "sh":
    case "zsh":
    case "bash":
      return "shell";
    case "vue":
      return "html";
    default:
      if (lower.endsWith(".blade.php")) return "html";
      return "plaintext";
  }
}
