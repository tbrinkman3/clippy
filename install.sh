#!/usr/bin/env bash
set -euo pipefail

REPO="tylerbrinkman/clippy"
INSTALL_DIR="/usr/local/bin"
PLIST_DIR="$HOME/Library/LaunchAgents"
PLIST_NAME="com.user.clippyd.plist"

# Detect architecture
ARCH=$(uname -m)
if [ "$ARCH" = "arm64" ]; then
  TARGET="aarch64-apple-darwin"
elif [ "$ARCH" = "x86_64" ]; then
  TARGET="x86_64-apple-darwin"
else
  echo "Unsupported architecture: $ARCH" >&2
  exit 1
fi

echo "Fetching latest release..."
TAG=$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
  | grep '"tag_name"' | sed 's/.*"tag_name": *"\([^"]*\)".*/\1/')

if [ -z "$TAG" ]; then
  echo "Could not determine latest release tag." >&2
  exit 1
fi

TARBALL="clippy-${TAG}-${TARGET}.tar.gz"
URL="https://github.com/${REPO}/releases/download/${TAG}/${TARBALL}"

echo "Downloading ${TARBALL}..."
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

curl -fsSL "$URL" -o "$TMP/$TARBALL"
tar -xzf "$TMP/$TARBALL" -C "$TMP"

echo "Installing binaries to ${INSTALL_DIR} (may require sudo)..."
sudo cp "$TMP/clippy" "$INSTALL_DIR/clippy"
sudo cp "$TMP/clippyd" "$INSTALL_DIR/clippyd"
sudo chmod +x "$INSTALL_DIR/clippy" "$INSTALL_DIR/clippyd"

echo "Installing launchd plist..."
mkdir -p "$PLIST_DIR"
# Plist is embedded inline so this script works when piped via curl | sh
cat > "$PLIST_DIR/$PLIST_NAME" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.user.clippyd</string>
  <key>ProgramArguments</key>
  <array>
    <string>${INSTALL_DIR}/clippyd</string>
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
    <string>${HOME}</string>
  </dict>
</dict>
</plist>
PLIST

echo "Loading daemon..."
launchctl unload "$PLIST_DIR/$PLIST_NAME" 2>/dev/null || true
launchctl load "$PLIST_DIR/$PLIST_NAME"

echo ""
echo "Done! clippyd is running in the background."
echo ""
echo "Add to Hammerspoon (~/.hammerspoon/init.lua):"
echo '  hs.hotkey.bind({"cmd", "shift"}, "v", function()'
echo '    hs.execute("/usr/local/bin/clippy &")'
echo '  end)'
echo ""
echo "Config file: ~/.config/clippy/config.toml (created on first run)"
echo "Daemon logs: /tmp/clippyd.log"
