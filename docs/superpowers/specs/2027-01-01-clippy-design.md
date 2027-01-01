# clippy — macOS Clipboard Manager

## Intent

Personal macOS clipboard manager in Rust. Full ownership over behavior and config. Triggered via Hammerspoon (CLI invocation), no menu bar icon, no prefs UI.

## Goals

- Persist clipboard history locally in SQLite
- Fast floating search UI invoked by `clippy` CLI command
- Config file driven (`~/.config/clippy/config.toml`)

## Non-goals

- Menu bar / status bar icon
- Preferences UI
- Cross-platform support
- Image/file clipboard content in v1 (placeholders only)
- Auto-paste (user pastes manually after selection copies to clipboard)

## Anti-goals

- Daemon that exposes a network or Unix socket API
- Sync / cloud features

## Constraints

- macOS only
- Triggered by Hammerspoon via `hs.execute("clippy")` — must be CLI-invocable
- Accessibility permission required for `clippyd` to read NSPasteboard reliably

## Approaches Considered

**A — egui + direct SQLite (chosen):** Two binaries share one SQLite file. Daemon writes, popup reads directly. No IPC. egui renders to Metal. Pure Rust, simple, fast to build.

**B — Native AppKit via objc2:** Looks more native, more boilerplate, ObjC FFI complexity throughout UI layer. Not worth it for a personal tool.

**C — Single binary with thread:** One process does both clipboard polling and UI. Rejected — popup process must exit after selection; daemon must persist. Different lifecycles.

## Architecture

### Workspace layout

```
clippy/
  Cargo.toml           # workspace
  crates/
    clippy-core/       # shared types, DB, config
    clippyd/           # daemon binary
    clippy/            # popup UI binary
  launchd/
    com.user.clippyd.plist
```

### `clippyd` (daemon)

- Polls `NSPasteboard` `changeCount` every `poll_interval_ms` (default 500ms) via `objc2-app-kit`
- On change: reads content
  - Text: inserts row into `items` table (`content TEXT, created_at INTEGER UNIX timestamp`)
  - Non-text: inserts placeholder `[image]` / `[file]` with TODO comment for future implementation
- Duplicates allowed — each copy event creates a new row (list is ordered by recency)
- Trims rows beyond `max_history` (default 500) after each insert (delete oldest)
- Respects `ignore_patterns` (regex list) — matching content is not stored
- No IPC server; popup reads DB directly
- Ships with launchd plist; user installs manually with `launchctl load`

### `clippy` (popup UI)

- Opens floating `eframe`/`egui` window: always-on-top, no dock entry, no title bar
- Single-instance via lockfile at `/tmp/clippy.lock` — if already running, sends `SIGUSR1` to existing process to bring window to front, then exits
- Window position: center of primary screen
- On open: search box auto-focused, history list beneath (newest first)
- Typing: case-insensitive substring filter
- `↑`/`↓`: navigate list
- `Enter` or click: write selected item to clipboard via `arboard`, close window
- `Esc`: close without action
- Window loses focus: close without action

### Storage

- `rusqlite` (bundled), WAL mode, busy-timeout 1000ms on reader
- DB path: `~/.local/share/clippy/history.db`
- Schema:

```sql
CREATE TABLE items (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  content    TEXT NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE INDEX items_created_at ON items(created_at DESC);
```

### Config (`~/.config/clippy/config.toml`)

```toml
max_history = 500
poll_interval_ms = 500
ignore_patterns = []
# ignore_patterns = ["^sk-", "password"]
```

### Stack

| Crate | Purpose |
|-------|---------|
| `egui` + `eframe` | Popup UI, Metal renderer |
| `rusqlite` (bundled) | SQLite storage |
| `objc2`, `objc2-foundation`, `objc2-app-kit` | NSPasteboard polling in daemon |
| `arboard` | Write selected item back to clipboard |
| `serde` + `toml` | Config parsing |
| `regex` | Ignore pattern matching |

## What's Left to Builder

- Exact egui widget layout and styling
- launchd plist `EnvironmentVariables` (PATH for `clippyd`)
- `SIGUSR1` handler implementation for bring-to-front
- Error handling strategy (daemon: log and continue; popup: stderr + exit 1)
