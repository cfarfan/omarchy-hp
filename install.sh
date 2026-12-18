#!/usr/bin/env bash
set -euo pipefail

if [[ $EUID -eq 0 ]]; then
  echo "Error: Run install.sh as your regular user, not with sudo." >&2
  exit 1
fi

SKIP_KEYBINDS=false
SKIP_TMPFILES=false

usage() {
  cat <<'EOF'
Usage: ./install.sh [OPTIONS]

Build and install omarchy-hp (Rust daemon, Omarchy bar plugin, tmpfiles sysfs
permissions, optional Hyprland keybindings, and systemd user service).

Options:
  --skip-keybinds      Skip installing Hyprland keybindings
  --skip-tmpfiles      Skip installing /etc/tmpfiles.d/omarchy-hp.conf (no sudo)
  -h, --help           Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --skip-keybinds) SKIP_KEYBINDS=true; shift ;;
    --skip-tmpfiles) SKIP_TMPFILES=true; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $1" >&2; usage >&2; exit 1 ;;
  esac
done

REPO_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
CONFIG_HOME="${XDG_CONFIG_HOME:-$HOME/.config}"
PLUGIN_DEST="$CONFIG_HOME/omarchy/plugins/cfarfan.hp"
SERVICE_DEST="$CONFIG_HOME/systemd/user/omarchy-hp.service"
HYPR_BINDINGS="$CONFIG_HOME/hypr/bindings.lua"
BIN_DEST="$HOME/.local/bin/omarchy-hp"

# Added with `omarchy plugin add`, this repo is itself the plugin folder. The
# shell watches that folder, so the build goes elsewhere to keep cargo's
# thousands of writes from reloading the plugin over and over.
IN_PLACE=false
TARGET_DIR="$REPO_DIR/target"
if [[ "$(realpath -m "$REPO_DIR")" == "$(realpath -m "$PLUGIN_DEST")" ]]; then
  IN_PLACE=true
  TARGET_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/omarchy-hp/target"
fi
PLUGIN_REPLACED=false

if [[ -n "${CARGO:-}" && -x "$CARGO" ]]; then
  CARGO_BIN="$CARGO"
elif [[ -x "$HOME/.cargo/bin/cargo" ]]; then
  CARGO_BIN="$HOME/.cargo/bin/cargo"
elif command -v cargo >/dev/null 2>&1; then
  CARGO_BIN="$(command -v cargo)"
else
  echo "Error: cargo not found. Install Rust (rustup or pacman -S rust) first." >&2
  exit 1
fi

strip_block() {
  local file="$1" start_m="$2" end_m="$3"
  local tmp
  tmp="$(mktemp)"
  awk -v start="$start_m" -v end="$end_m" '
    $0 == start { skip = 1; next }
    $0 == end { skip = 0; drop_blank = 1; next }
    drop_blank && $0 == "" { drop_blank = 0; next }
    { drop_blank = 0 }
    !skip { print }
  ' "$file" > "$tmp"
  mv "$tmp" "$file"
}

echo "Building omarchy-hp (release)..."
"$CARGO_BIN" build --release --manifest-path "$REPO_DIR/Cargo.toml" --target-dir "$TARGET_DIR"

echo "Installing binary and prompt helper..."
install -Dm755 "$TARGET_DIR/release/omarchy-hp" "$BIN_DEST"
install -Dm755 "$REPO_DIR/gui/omarchy-hp-prompt" "$HOME/.local/bin/omarchy-hp-prompt"

if [[ "$IN_PLACE" == true ]]; then
  echo "Omarchy shell plugin already in place at $PLUGIN_DEST."
elif [[ -d "$PLUGIN_DEST/.git" ]]; then
  # A checkout made by `omarchy plugin add` is not ours to overwrite.
  echo "Leaving the git-managed plugin at $PLUGIN_DEST alone (update it with: omarchy plugin update cfarfan.hp)."
else
  echo "Installing Omarchy shell plugin to $PLUGIN_DEST..."
  [[ -d "$PLUGIN_DEST" ]] && PLUGIN_REPLACED=true
  rm -rf "$PLUGIN_DEST"
  mkdir -p "$PLUGIN_DEST"
  cp -r "$REPO_DIR/manifest.json" "$REPO_DIR/BarWidget.qml" "$REPO_DIR/i18n" "$PLUGIN_DEST/"
fi

if [[ "$SKIP_TMPFILES" == false ]]; then
  echo "Installing tmpfiles permissions for HP sysfs controls..."
  sudo install -Dm644 "$REPO_DIR/tmpfiles/omarchy-hp.conf" /etc/tmpfiles.d/omarchy-hp.conf
  sudo systemd-tmpfiles --create /etc/tmpfiles.d/omarchy-hp.conf
fi

if [[ "$SKIP_KEYBINDS" == false ]]; then
  echo "Configuring Hyprland HP keybindings in $HYPR_BINDINGS..."
  mkdir -p "$(dirname "$HYPR_BINDINGS")"
  if [[ -f "$HYPR_BINDINGS" ]]; then
    cp "$HYPR_BINDINGS" "${HYPR_BINDINGS}.bak.$(date +%s)"
    strip_block "$HYPR_BINDINGS" "-- BEGIN omarchy-hp" "-- END omarchy-hp"
  else
    touch "$HYPR_BINDINGS"
  fi

  cat >> "$HYPR_BINDINGS" <<'EOF'

-- BEGIN omarchy-hp
-- HP Control shortcuts (managed by omarchy-hp)
o.bind("SUPER + ALT + H", "HP Control", "omarchy-hp toggle-popup")
o.bind("SUPER + ALT + P", "Cycle HP thermal profile", "omarchy-hp next-perf --notify", { locked = true })
o.bind("SUPER + ALT + F", "Toggle HP fan max mode", "omarchy-hp toggle-fan --notify", { locked = true })
-- END omarchy-hp
EOF

  if command -v hyprctl >/dev/null 2>&1 && [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
    hyprctl reload >/dev/null
  fi
fi

echo "Installing systemd user service to $SERVICE_DEST..."
install -Dm644 "$REPO_DIR/systemd/omarchy-hp.service" "$SERVICE_DEST"
systemctl --user daemon-reload
systemctl --user enable omarchy-hp.service
# restart (not just start) so an already-running daemon picks up the new binary
systemctl --user restart omarchy-hp.service

if command -v omarchy >/dev/null 2>&1; then
  omarchy plugin validate "$PLUGIN_DEST"
  omarchy bar put cfarfan.hp --section right || true

  # A running shell keeps the widget code it already loaded, so a replaced
  # plugin needs a shell restart (the bar blinks for a moment).
  if [[ "$PLUGIN_REPLACED" == true ]] && command -v omarchy-restart-shell >/dev/null 2>&1; then
    echo "Restarting the Omarchy shell to load the updated widget..."
    omarchy-restart-shell >/dev/null 2>&1 || echo "Could not restart the shell; run omarchy-restart-shell yourself." >&2
  fi
fi

echo "Done! Config lives at ~/.config/omarchy-hp/config.toml"
