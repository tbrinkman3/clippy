# clippy Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a two-binary macOS clipboard manager — `clippyd` (daemon) watches the clipboard and persists history to SQLite, `clippy` (popup) provides a floating egui search UI triggered by CLI.

**Architecture:** Cargo workspace with three crates: `clippy-core` (shared types, DB, config), `clippyd` (daemon binary), `clippy` (popup binary). Both binaries share one SQLite file directly — no IPC. Single-instance enforcement via lockfile + SIGUSR1.

**Tech Stack:** `egui`/`eframe` (UI), `rusqlite` bundled (storage), `objc2`/`objc2-app-kit` (NSPasteboard), `arboard` (clipboard write-back), `serde`/`toml` (config), `regex` (ignore patterns)

**Spec:** `docs/superpowers/specs/2027-01-01-clippy-design.md`

## Global Constraints

- macOS only; `aarch64-apple-darwin` and `x86_64-apple-darwin` targets
- Rust edition 2024, rust-version 1.85
- DB path: `~/.local/share/clippy/history.db`
- Config path: `~/.config/clippy/config.toml`
- Lockfile path: `/tmp/clippy.lock`
- Config defaults: `max_history = 500`, `poll_interval_ms = 500`, `ignore_patterns = []`
- SQLite: WAL mode, busy-timeout 1000ms on reader side
- Daemon error strategy: log to stderr and continue; popup error strategy: eprintln + exit 1

## Review Focus

- **Stale lockfile after crash:** PID in `/tmp/clippy.lock` may belong to an unrelated process. Before sending SIGUSR1, verify `/proc`-equivalent — on macOS use `kill(pid, 0)` to check process exists; if not, overwrite lockfile. Test added to Task 4.
- **DB directory missing on first run:** `~/.local/share/clippy/` may not exist. `open_db` must call `fs::create_dir_all` before opening. Test added to Task 2.
- **Config file absent:** `load_config` must return defaults when file does not exist, not an error. Test added to Task 1.
- **Non-UTF8 clipboard data:** NSPasteboard text is nominally UTF-8, but `from_utf8` can fail on malformed data. Daemon must silently skip malformed content rather than panic. Test added to Task 3.
- **Search with special regex chars in query:** Search is substring, not regex — query must be treated as a literal string (use `str::contains`, not a regex). Test added to Task 5.

---

## File Map

```
clippy/
  Cargo.toml                                      # workspace manifest
  .gitignore
  crates/
    clippy-core/
      Cargo.toml
      src/
        lib.rs                                    # re-exports
        types.rs                                  # ClipItem
        config.rs                                 # Config, load_config
        db.rs                                     # Database, open_db, insert_item, list_items, trim_history
    clippyd/
      Cargo.toml
      src/
        main.rs                                   # poll loop, signal handling
        clipboard.rs                              # NSPasteboard wrapper
    clippy/
      Cargo.toml
      src/
        main.rs                                   # lockfile check, launch eframe
        lockfile.rs                               # LockFile: write, read, signal, release
        app.rs                                    # ClippyApp: egui App impl
  launchd/
    com.user.clippyd.plist
  install.sh
  .github/
    workflows/
      release.yml
```

---

## Task 1: Workspace scaffold + clippy-core types and config

**Files:**
- Create: `Cargo.toml` (workspace)
- Create: `.gitignore`
- Create: `crates/clippy-core/Cargo.toml`
- Create: `crates/clippy-core/src/lib.rs`
- Create: `crates/clippy-core/src/types.rs`
- Create: `crates/clippy-core/src/config.rs`
- Test: `crates/clippy-core/src/config.rs` (inline `#[cfg(test)]`)

**Interfaces:**
- Produces:
  - `ClipItem { id: i64, content: String, created_at: i64 }`
  - `Config { max_history: usize, poll_interval_ms: u64, ignore_patterns: Vec<String> }` — all fields `#[serde(default)]`
  - `load_config() -> Config` — reads `~/.config/clippy/config.toml`; returns `Config::default()` on missing file; exits with error message on malformed TOML

- [ ] **Step 1: Init git repo**

```bash
cd /Users/tylerbrinkman/Documents/tools/clippy
git init
```

- [ ] **Step 2: Write workspace `Cargo.toml`**

```toml
[workspace]
resolver = "2"
members = ["crates/clippy-core", "crates/clippyd", "crates/clippy"]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.85"

[workspace.dependencies]
clippy-core = { path = "crates/clippy-core" }
rusqlite = { version = "0.32", features = ["bundled"] }
serde = { version = "1", features = ["derive"] }
toml = "0.8"
regex = "1"
arboard = "3"
egui = "0.29"
eframe = { version = "0.29", features = ["default"] }
```

- [ ] **Step 3: Write `.gitignore`**

Standard Rust `.gitignore` (target/, Cargo.lock for binaries — actually keep Cargo.lock for binaries per convention).

- [ ] **Step 4: Write `crates/clippy-core/Cargo.toml`**

```toml
[package]
name = "clippy-core"
version.workspace = true
edition.workspace = true
rust-version.workspace = true

[dependencies]
rusqlite = { workspace = true }
serde = { workspace = true }
toml = { workspace = true }
regex = { workspace = true }
```

- [ ] **Step 5: Write `crates/clippy-core/src/types.rs`**

`ClipItem` struct with fields `id: i64`, `content: String`, `created_at: i64` (Unix timestamp seconds). Derive `Debug`, `Clone`.

- [ ] **Step 6: Write failing config tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_load_config_missing_file_returns_defaults() {
        let cfg = load_config_from_path("/tmp/clippy_nonexistent_config.toml");
        assert_eq!(cfg.max_history, 500);
        assert_eq!(cfg.poll_interval_ms, 500);
        assert!(cfg.ignore_patterns.is_empty());
    }

    #[test]
    fn test_load_config_partial_override() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        writeln!(f, "max_history = 100").unwrap();
        let cfg = load_config_from_path(f.path().to_str().unwrap());
        assert_eq!(cfg.max_history, 100);
        assert_eq!(cfg.poll_interval_ms, 500); // default preserved
    }
}
```

Add `tempfile = "3"` to `[dev-dependencies]` in clippy-core's `Cargo.toml`.

- [ ] **Step 7: Run tests to verify they fail**

```bash
cd /Users/tylerbrinkman/Documents/tools/clippy
cargo test -p clippy-core 2>&1 | head -20
```

Expected: compile error — `load_config_from_path` not defined.

- [ ] **Step 8: Implement `Config` and `load_config` in `config.rs`**

`Config` derives `Deserialize`, `Default`. Implement `load_config_from_path(path: &str) -> Config`: read file to string (return `Config::default()` on `io::ErrorKind::NotFound`), parse with `toml::from_str`, exit with message on parse error. `load_config() -> Config` calls `load_config_from_path` with `~/.config/clippy/config.toml` (expand `~` via `std::env::var("HOME")`).

- [ ] **Step 9: Run tests to verify they pass**

```bash
cargo test -p clippy-core
```

Expected: all pass.

- [ ] **Step 10: Commit**

```bash
git add Cargo.toml .gitignore crates/clippy-core
git commit -m "feat: workspace scaffold and clippy-core types + config"
```

---

## Task 2: clippy-core database layer

**Files:**
- Create: `crates/clippy-core/src/db.rs`
- Modify: `crates/clippy-core/src/lib.rs` — add `pub mod db`

**Interfaces:**
- Consumes: `ClipItem` from `types.rs`
- Produces:
  - `Database` struct (wraps `rusqlite::Connection`)
  - `open_db(path: &str) -> Database` — creates parent dirs, opens with WAL + busy_timeout(1000)
  - `Database::insert_item(&self, content: &str, created_at: i64)`
  - `Database::list_items(&self, filter: Option<&str>, limit: usize) -> Vec<ClipItem>` — newest first, substring filter (case-insensitive via `LOWER`)
  - `Database::trim_history(&self, max: usize)` — deletes oldest rows beyond max
  - `Database::item_count(&self) -> usize`

- [ ] **Step 1: Write failing database tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn in_memory() -> Database {
        open_db(":memory:")
    }

    #[test]
    fn test_insert_and_list() {
        let db = in_memory();
        db.insert_item("hello world", 1000);
        db.insert_item("foo bar", 2000);
        let items = db.list_items(None, 100);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].content, "foo bar"); // newest first
    }

    #[test]
    fn test_list_filter_case_insensitive() {
        let db = in_memory();
        db.insert_item("Hello World", 1000);
        db.insert_item("foo bar", 2000);
        let items = db.list_items(Some("hello"), 100);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].content, "Hello World");
    }

    #[test]
    fn test_trim_history() {
        let db = in_memory();
        for i in 0..10i64 {
            db.insert_item(&format!("item {i}"), i);
        }
        db.trim_history(5);
        assert_eq!(db.item_count(), 5);
    }

    #[test]
    fn test_open_db_creates_parent_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/clippy.db");
        let db = open_db(path.to_str().unwrap());
        db.insert_item("test", 1);
        assert_eq!(db.item_count(), 1);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

```bash
cargo test -p clippy-core db 2>&1 | head -20
```

Expected: compile error.

- [ ] **Step 3: Implement `db.rs`**

`open_db`: call `fs::create_dir_all` on parent dir (skip for `:memory:`), open connection, `PRAGMA journal_mode=WAL`, `PRAGMA busy_timeout=1000`, create table + index if not exists. `insert_item`: `INSERT INTO items (content, created_at) VALUES (?, ?)`. `list_items`: `SELECT id, content, created_at FROM items WHERE LOWER(content) LIKE LOWER('%'||?||'%') ORDER BY created_at DESC LIMIT ?` — when filter is `None` use `'%'` as the filter arg. `trim_history`: `DELETE FROM items WHERE id NOT IN (SELECT id FROM items ORDER BY created_at DESC LIMIT ?)`. `item_count`: `SELECT COUNT(*) FROM items`.

- [ ] **Step 4: Run tests to verify they pass**

```bash
cargo test -p clippy-core
```

Expected: all pass.

- [ ] **Step 5: Commit**

```bash
git add crates/clippy-core/src/db.rs crates/clippy-core/src/lib.rs
git commit -m "feat: clippy-core database layer"
```

---

## Task 3: clippyd daemon

**Files:**
- Create: `crates/clippyd/Cargo.toml`
- Create: `crates/clippyd/src/main.rs`
- Create: `crates/clippyd/src/clipboard.rs`

**Interfaces:**
- Consumes: `clippy_core::{config::load_config, db::open_db}`
- Produces: `clippyd` binary

- [ ] **Step 1: Write `crates/clippyd/Cargo.toml`**

```toml
[package]
name = "clippyd"
version.workspace = true
edition.workspace = true
rust-version.workspace = true

[[bin]]
name = "clippyd"
path = "src/main.rs"

[dependencies]
clippy-core = { workspace = true }
rusqlite = { workspace = true }

[target.'cfg(target_os = "macos")'.dependencies]
objc2 = "0.5"
objc2-foundation = { version = "0.2", features = ["NSString"] }
objc2-app-kit = { version = "0.2", features = ["NSPasteboard"] }
```

- [ ] **Step 2: Write `clipboard.rs`**

`Clipboard` struct with `last_change_count: i64`. Implement:
- `Clipboard::new() -> Self` — calls `NSPasteboard::generalPasteboard()`, stores initial change count
- `Clipboard::poll(&mut self) -> Option<ClipboardContent>` — calls `changeCount()`, if different stores new count and reads content
- `ClipboardContent` enum: `Text(String)`, `NonText(&'static str)` where the str is `"[image]"` or `"[file]"` or `"[unknown]"`

For reading: check `availableTypeFromArray` for `NSPasteboardTypeString` first. If present, read as string with `stringForType`. Validate UTF-8 with `String::from_utf8` — return `None` on failure (silently skip malformed). If not text, return `NonText("[image]")` for `NSPasteboardTypePNG`/`TIFF`, `NonText("[file]")` for file URLs, else `NonText("[unknown]")`.

Add `// TODO: implement image/file content storage` comment in the NonText arm.

- [ ] **Step 3: Write a compile-check test for clipboard types**

```rust
#[test]
fn test_clipboard_content_variants() {
    // Ensures all variants remain accessible
    let _t = ClipboardContent::Text("hello".to_string());
    let _n = ClipboardContent::NonText("[image]");
}
```

- [ ] **Step 4: Write `main.rs`**

1. Load config via `load_config()`
2. Compile `ignore_patterns` into `Vec<Regex>` at startup — exit with message on invalid pattern
3. Open DB via `open_db(&db_path)`
4. Loop:
   - `thread::sleep(Duration::from_millis(config.poll_interval_ms))`
   - Call `clipboard.poll()`
   - If `Some(ClipboardContent::Text(s))`: check ignore patterns (skip if any match), `db.insert_item(&s, unix_now())`, `db.trim_history(config.max_history)`
   - If `Some(ClipboardContent::NonText(placeholder))`: `db.insert_item(placeholder, unix_now())`, `db.trim_history(config.max_history)`
   - If `None`: continue

- [ ] **Step 5: Verify daemon compiles**

```bash
cargo build -p clippyd 2>&1
```

Expected: compiles without error. (Runtime test requires macOS + clipboard access — manual.)

- [ ] **Step 6: Commit**

```bash
git add crates/clippyd
git commit -m "feat: clippyd clipboard polling daemon"
```

---

## Task 4: clippy lockfile + single-instance

**Files:**
- Create: `crates/clippy/Cargo.toml`
- Create: `crates/clippy/src/lockfile.rs`
- Create: `crates/clippy/src/main.rs` (stub — full UI in Task 5)

**Interfaces:**
- Produces:
  - `LockFile` struct
  - `LockFile::acquire() -> Result<LockFile, ExistingPid>` — writes own PID; `ExistingPid(u32)`
  - `LockFile::release(&self)` — deletes lockfile (called on Drop)
  - `send_focus_signal(pid: u32) -> Result<(), ()>` — sends SIGUSR1 if process exists (use `kill(pid, 0)` check first), returns `Err` on stale PID

- [ ] **Step 1: Write `crates/clippy/Cargo.toml`**

```toml
[package]
name = "clippy"
version.workspace = true
edition.workspace = true
rust-version.workspace = true

[[bin]]
name = "clippy"
path = "src/main.rs"

[dependencies]
clippy-core = { workspace = true }
arboard = { workspace = true }
egui = { workspace = true }
eframe = { workspace = true }

[target.'cfg(target_os = "macos")'.dependencies]
objc2 = "0.5"
objc2-app-kit = { version = "0.2", features = ["NSApplication"] }
```

- [ ] **Step 2: Write failing lockfile tests**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_acquire_writes_and_release_deletes() {
        let path = "/tmp/clippy_test.lock";
        // Ensure clean state
        let _ = std::fs::remove_file(path);
        let lock = LockFile::acquire_at(path).expect("should acquire");
        assert!(std::path::Path::new(path).exists());
        lock.release();
        assert!(!std::path::Path::new(path).exists());
    }

    #[test]
    fn test_acquire_returns_existing_pid_when_locked() {
        let path = "/tmp/clippy_test2.lock";
        let _ = std::fs::remove_file(path);
        let _lock = LockFile::acquire_at(path).expect("first acquire");
        let result = LockFile::acquire_at(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_stale_lockfile_overwritten() {
        let path = "/tmp/clippy_test3.lock";
        // Write a PID that definitely doesn't exist
        std::fs::write(path, "99999999").unwrap();
        let lock = LockFile::acquire_at(path).expect("should overwrite stale lock");
        lock.release();
    }
}
```

`LockFile::acquire_at(path: &str)` is the testable version; `LockFile::acquire()` calls it with `/tmp/clippy.lock`.

- [ ] **Step 3: Run tests to verify they fail**

```bash
cargo test -p clippy lockfile 2>&1 | head -20
```

Expected: compile error.

- [ ] **Step 4: Implement `lockfile.rs`**

`acquire_at(path)`: try reading existing file → parse as `u32` PID → check liveness with `unsafe { libc::kill(pid as i32, 0) }` (add `libc = "0.2"` to deps) → if alive, return `Err(ExistingPid(pid))`; if dead/missing/unreadable, write own PID (`std::process::id()`) to file, return `Ok(LockFile { path })`. `release`: `fs::remove_file`. Implement `Drop` calling `release`.

`send_focus_signal(pid: u32)`: check liveness with `kill(pid, 0)`, if alive send `kill(pid, libc::SIGUSR1)`, return `Ok(())`. If dead, return `Err(())`.

- [ ] **Step 5: Run tests to verify they pass**

```bash
cargo test -p clippy lockfile
```

Expected: all pass.

- [ ] **Step 6: Write stub `main.rs`**

```rust
fn main() {
    // Full implementation in Task 5
    println!("clippy stub");
}
```

- [ ] **Step 7: Verify workspace builds**

```bash
cargo build --workspace 2>&1
```

Expected: compiles.

- [ ] **Step 8: Commit**

```bash
git add crates/clippy
git commit -m "feat: clippy lockfile and single-instance guard"
```

---

## Task 5: clippy egui popup UI

**Files:**
- Create: `crates/clippy/src/app.rs`
- Modify: `crates/clippy/src/main.rs` — full implementation

**Interfaces:**
- Consumes:
  - `LockFile::acquire() -> Result<LockFile, ExistingPid>` and `send_focus_signal(pid)` from `lockfile.rs`
  - `clippy_core::config::load_config()`
  - `clippy_core::db::{open_db, Database}`
  - `arboard::Clipboard`
- Produces: `clippy` binary (popup UI)

- [ ] **Step 1: Write search filter test (inline in `app.rs`)**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_case_insensitive_substring() {
        let items = vec![
            "Hello World".to_string(),
            "foo bar".to_string(),
            "hello rust".to_string(),
        ];
        let filtered = filter_items(&items, "hello");
        assert_eq!(filtered.len(), 2);
        assert!(filtered.contains(&&"Hello World".to_string()));
        assert!(filtered.contains(&&"hello rust".to_string()));
    }

    #[test]
    fn test_filter_special_chars_treated_as_literal() {
        let items = vec!["price $5.00".to_string(), "regex (test)".to_string()];
        // Should not panic or fail on regex special chars
        let filtered = filter_items(&items, "(test)");
        assert_eq!(filtered.len(), 1);
    }

    #[test]
    fn test_filter_empty_query_returns_all() {
        let items = vec!["a".to_string(), "b".to_string()];
        let filtered = filter_items(&items, "");
        assert_eq!(filtered.len(), 2);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

```bash
cargo test -p clippy app 2>&1 | head -20
```

Expected: compile error.

- [ ] **Step 3: Implement `filter_items` in `app.rs`**

```rust
pub fn filter_items<'a>(items: &'a [String], query: &str) -> Vec<&'a String> {
    if query.is_empty() {
        return items.iter().collect();
    }
    let q = query.to_lowercase();
    items.iter().filter(|s| s.to_lowercase().contains(&q)).collect()
}
```

- [ ] **Step 4: Run tests to verify they pass**

```bash
cargo test -p clippy app
```

Expected: all pass.

- [ ] **Step 5: Implement `ClippyApp` struct in `app.rs`**

Fields: `items: Vec<String>` (all history content), `query: String`, `selected: usize`, `db: Database`, `should_close: bool`.

Constructor `ClippyApp::new(db: Database) -> Self`: load items via `db.list_items(None, 500)`, extract content strings, `selected = 0`.

Implement `eframe::App for ClippyApp`:
- `update(&mut self, ctx, frame)`:
  1. Check `FOCUS_REQUESTED` `AtomicBool` (see main.rs step); if set, `ctx.send_viewport_cmd(egui::ViewportCommand::Focus)`, clear flag.
  2. Handle `Escape` key: `ctx.send_viewport_cmd(egui::ViewportCommand::Close)`.
  3. If window loses focus (`ctx.input(|i| i.focused)` is false): `ctx.send_viewport_cmd(egui::ViewportCommand::Close)`.
  4. `egui::CentralPanel::default().show(ctx, |ui| { ... })`:
     - Search box: `ui.text_edit_singleline(&mut self.query)` — request focus on first frame via `response.request_focus()`.
     - On query change: reset `self.selected = 0`.
     - Compute `filtered = filter_items(&self.items, &self.query)`.
     - `egui::ScrollArea::vertical().show(ui, |ui| { for (i, item) in filtered.iter().enumerate() { ... } })`:
       - Truncate display to first line, max 80 chars.
       - `ui.selectable_label(self.selected == i, display_text)` — on click set `selected = i`.
       - Handle `↑`/`↓` keys to change `self.selected`, clamp to `filtered.len()`.
     - Handle `Enter` key: call `self.copy_selected(&filtered)`.
  5. If `self.should_close`: `ctx.send_viewport_cmd(egui::ViewportCommand::Close)`.

`copy_selected(&mut self, filtered: &[&String])`: if `filtered` is empty, return; write `filtered[self.selected]` to clipboard via `arboard::Clipboard::new().unwrap().set_text(...)`, set `self.should_close = true`.

- [ ] **Step 6: Implement `main.rs`**

```rust
static FOCUS_REQUESTED: AtomicBool = AtomicBool::new(false);
```

Flow:
1. `load_config()`
2. `LockFile::acquire()` — on `Err(ExistingPid(pid))`: call `send_focus_signal(pid)`, exit 0.
3. Install `SIGUSR1` handler (use `signal_hook` crate or `libc` directly) that sets `FOCUS_REQUESTED.store(true, Ordering::Relaxed)`.
4. Open DB with `open_db(&db_path)` — `db_path` from `HOME` env var.
5. Set macOS activation policy to `.accessory` (no dock icon) via objc2:
   ```rust
   // Set before eframe::run_native so window appears without dock entry
   unsafe {
       use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
       let app = NSApplication::sharedApplication();
       app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
   }
   ```
6. `eframe::run_native("clippy", native_options(), Box::new(|cc| Ok(Box::new(ClippyApp::new(db)))))` 

`native_options()` returns `eframe::NativeOptions` with a `viewport: egui::ViewportBuilder` configured as: `.with_inner_size([600.0, 400.0])`, `.with_decorations(false)`, `.with_always_on_top()`, `.with_resizable(false)`. Center by computing `(screen_size - window_size) / 2` and calling `.with_position(pos)` — use `eframe::monitor_size` or default to `[960.0, 540.0]` offset as a fallback.

Add `signal-hook = "0.3"` to Cargo.toml deps.

- [ ] **Step 7: Verify binary compiles**

```bash
cargo build -p clippy 2>&1
```

Expected: compiles. (UI correctness is manual — run `./target/debug/clippy` after `clippyd` has recorded some history.)

- [ ] **Step 8: Commit**

```bash
git add crates/clippy/src/app.rs crates/clippy/src/main.rs crates/clippy/Cargo.toml
git commit -m "feat: clippy egui popup UI"
```

---

## Task 6: launchd plist + install script

**Files:**
- Create: `launchd/com.user.clippyd.plist`
- Create: `install.sh`

**Interfaces:**
- Consumes: `clippyd` and `clippy` binaries from GitHub release tarball

- [ ] **Step 1: Write `launchd/com.user.clippyd.plist`**

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.user.clippyd</string>
  <key>ProgramArguments</key>
  <array>
    <string>/usr/local/bin/clippyd</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>StandardErrorPath</key>
  <string>/tmp/clippyd.log</string>
  <key>EnvironmentVariables</key>
  <dict>
    <key>HOME</key>
    <string>PLACEHOLDER_HOME</string>
  </dict>
</dict>
</plist>
```

`install.sh` will replace `PLACEHOLDER_HOME` with `$HOME` at install time.

- [ ] **Step 2: Write `install.sh`**

Script actions:
1. Detect arch (`uname -m`): set `TARGET=aarch64-apple-darwin` or `x86_64-apple-darwin`
2. Fetch latest release tag from GitHub API: `curl -s https://api.github.com/repos/tylerbrinkman/clippy/releases/latest | grep tag_name`
3. Download `clippy-$TAG-$TARGET.tar.gz` from release assets
4. Extract, copy `clippy` and `clippyd` to `/usr/local/bin/` (with `sudo`)
5. Copy plist to `~/Library/LaunchAgents/com.user.clippyd.plist`, replacing `PLACEHOLDER_HOME` with `$HOME`
6. `launchctl unload ~/Library/LaunchAgents/com.user.clippyd.plist 2>/dev/null || true`
7. `launchctl load ~/Library/LaunchAgents/com.user.clippyd.plist`
8. Print success message and Hammerspoon config hint

- [ ] **Step 3: Verify plist is valid XML**

```bash
plutil -lint launchd/com.user.clippyd.plist
```

Expected: `launchd/com.user.clippyd.plist: OK`

- [ ] **Step 4: Commit**

```bash
git add launchd/ install.sh
git commit -m "feat: launchd plist and install script"
```

---

## Task 7: GitHub Actions release CI + README

**Files:**
- Create: `.github/workflows/release.yml`
- Create: `README.md`

- [ ] **Step 1: Write `.github/workflows/release.yml`**

Trigger: `on: push: tags: ['v*']`

Two jobs: `build-aarch64` (runs-on: `macos-latest`) and `build-x86_64` (runs-on: `macos-13`).

Each job:
1. `actions/checkout@v4`
2. `dtolnay/rust-toolchain@stable`
3. `cargo build --release --workspace`
4. `tar -czf clippy-${{ github.ref_name }}-$TARGET.tar.gz -C target/release clippy clippyd`
5. Upload artifact

Final job `release`:
- `needs: [build-aarch64, build-x86_64]`
- Download both artifacts
- `softprops/action-gh-release@v2` to create release and attach both tarballs

- [ ] **Step 2: Write `README.md`**

Cover: what it is, install (one-liner `install.sh`), Hammerspoon config snippet, config file reference, building from source, launchd manual steps.

Hammerspoon snippet to include:

```lua
hs.hotkey.bind({"cmd", "shift"}, "v", function()
  hs.execute("/usr/local/bin/clippy &")
end)
```

- [ ] **Step 3: Push to GitHub and verify CI triggers on a tag**

```bash
git remote add origin https://github.com/tylerbrinkman/clippy.git
git push -u origin main
git tag v0.1.0
git push origin v0.1.0
```

Watch Actions tab for green builds.

- [ ] **Step 4: Commit README (CI file already pushed)**

```bash
git add .github/ README.md
git commit -m "feat: GitHub Actions release CI and README"
```
