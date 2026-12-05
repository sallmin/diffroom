# Diffroom

Standalone macOS app for reviewing local Git changes. Open a repository, pick a changed file, and inspect a read-only side-by-side or inline diff.

![Diffroom icon](assets/diffroom-icon.png)

## Install locally (macOS)

### 1. Prerequisites

- macOS 12 or newer (Apple Silicon recommended)
- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) stable
- Git (Xcode Command Line Tools or Homebrew)

```bash
# If Git / CLT are missing:
xcode-select --install

# If Rust is missing:
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Optional Git override when the app cannot find an executable:

```bash
export DIFFROOM_GIT=/opt/homebrew/bin/git
```

### 2. Clone and install dependencies

```bash
git clone <your-remote-url> diffroom
cd diffroom
npm install
```

### 3. Run in development

```bash
npm run tauri dev
```

This opens the Diffroom window with hot reload for the Vue frontend.

### 4. Build the macOS app

```bash
npm run tauri build
```

The release app is written to:

```text
src-tauri/target/release/bundle/macos/Diffroom.app
```

### 5. Install the built app

Copy it into Applications (or open it in place):

```bash
cp -R src-tauri/target/release/bundle/macos/Diffroom.app /Applications/
open /Applications/Diffroom.app
```

Or from Finder: open `src-tauri/target/release/bundle/macos/` and drag **Diffroom** into **Applications**.

Unsigned personal builds may show a Gatekeeper prompt the first time. Right-click the app → **Open**, or allow it in **System Settings → Privacy & Security**.

> DMG packaging is currently unreliable on macOS 27. Prefer installing the `.app` directly.

## Usage

1. Launch Diffroom.
2. Click **Open Repository…** (or press ⌘O) and choose a Git work tree.
3. Select a file in the sidebar to view the read-only diff.
4. Use **Side by side** / **Inline**, previous/next change, and refresh (⌘R) as needed.

## Useful commands

```bash
npm run tauri dev          # development window
npm run tauri build        # release .app
npm run build              # frontend-only production build
npm run test:rust          # Rust unit + Git matrix tests
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```

## Scope (v1)

Read-only review of staged, unstaged, untracked, and conflicted paths:

- Graphite / warm-ivory themes (system, light, dark)
- Side-by-side and inline Monaco diff
- Change navigation, trim-whitespace ignore, collapse unchanged
- Recent repositories, manual refresh, refresh on focus

No staging, commits, push, or merge resolution.

## Stack

| Piece | Choice |
|---|---|
| Shell | Tauri 2 |
| UI | Vue 3 + TypeScript + Vite |
| Diff editor | Monaco 0.58 |
| Git | Local `git` executable |
| Bundle ID | `com.diffroom.desktop` |
