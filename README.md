# clippy

A fast, keyboard-driven macOS clipboard manager written in Rust. Triggered via CLI — no menu bar icon, no preferences UI.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/tylerbrinkman/clippy/main/install.sh | sh
```

This downloads the latest release binaries for your architecture, installs them to `/usr/local/bin`, and starts the background daemon via launchd.

## Hammerspoon setup

Add to `~/.hammerspoon/init.lua`:

```lua
hs.hotkey.bind({"cmd", "shift"}, "v", function()
  hs.execute("/usr/local/bin/clippy &")
end)
```

Then reload your Hammerspoon config. `⌘⇧V` will pop up the clipboard search UI.

## Usage

- **Type** to filter history (case-insensitive substring match)
- **↑ / ↓** to navigate
- **Enter** or **click** to copy the selected item to clipboard
- **Esc** or click away to dismiss

## Config

Config file at `~/.config/clippy/config.toml` (created with defaults on first run):

```toml
max_history = 500
poll_interval_ms = 500
ignore_patterns = []

# Examples:
# ignore_patterns = ["^sk-", "(?i)password"]
```

| Field | Default | Description |
|-------|---------|-------------|
| `max_history` | `500` | Max clipboard entries to keep |
| `poll_interval_ms` | `500` | How often to check clipboard (ms) |
| `ignore_patterns` | `[]` | Regex patterns — matching entries are not stored |

## Data

- History DB: `~/.local/share/clippy/history.db`
- Daemon logs: `/tmp/clippyd.log`

## Manual launchd setup

If you prefer to install the plist yourself:

```sh
sed "s|PLACEHOLDER_HOME|$HOME|g" launchd/com.user.clippyd.plist \
  > ~/Library/LaunchAgents/com.user.clippyd.plist
launchctl load ~/Library/LaunchAgents/com.user.clippyd.plist
```

To stop the daemon:

```sh
launchctl unload ~/Library/LaunchAgents/com.user.clippyd.plist
```

## Build from source

```sh
git clone https://github.com/tylerbrinkman/clippy
cd clippy
cargo build --release
sudo cp target/release/{clippy,clippyd} /usr/local/bin/
```

Then install the launchd plist manually (see above).

## Architecture

Two binaries in one Cargo workspace:

- **`clippyd`** — background daemon. Polls `NSPasteboard` every 500ms, writes new entries to SQLite at `~/.local/share/clippy/history.db`.
- **`clippy`** — popup UI. Reads the same SQLite file directly (no IPC). Single-instance via `/tmp/clippy.lock`.
