# DebClip

Windows-style clipboard history manager for Linux. Press **Super+V** to browse, search, and paste from your clipboard history.

![DebClip demo](./screenshot.gif)

---

## Features

- **Super+V popup** — familiar Win+V experience
- **Search** — type to filter history
- **Delete** — remove individual entries (✕ button, or Delete/Backspace key)
- **Paste on click** — click an entry to paste it into the active window
- **Image support** — stores and displays copied images
- **Systemd daemon** — runs in the background, monitors clipboard changes
- **X11 & Wayland** — works on both

---

## Why DebClip?

The closest Linux equivalent to **Windows Win+V** — lightweight, zero-config, Super+V just works.

| Feature | **DebClip** | **CopyQ** | **GPaste** | **Pano** |
|---|---|---|---|---|
| **Super+V out of the box** | ✅ Built-in, zero config | ⚠️ Manual setup required | ❌ GNOME extension only | ✅ |
| **Works on any desktop** | ✅ GNOME/KDE/XFCE/i3/Sway | ✅ | ❌ GNOME only | ❌ GNOME 46+ only |
| **Opens at cursor position** | ✅ Like Windows Win+V | ✅ | ❌ | ✅ |
| **Systemd background service** | ✅ Proper daemon | ❌ Shell autostart | ❌ GNOME extension | ❌ GNOME extension |
| **Package size** | **1.7 MB** | ~15 MB | ~5 MB | Flatpak (~200 MB) |
| **Language / Speed** | Rust – compiled, fast | C++ – compiled | C – compiled | JS – interpreted |
| **Delete entries** | ✅ Button + keyboard | ✅ | ✅ | ❌ |
| **Pin items** | ✅ | ✅ | ❌ | ❌ |
| **DE independent** | ✅ (no DE lock-in) | ✅ | ❌ GNOME-centric | ❌ GNOME-centric |
| **Install method** | .deb / cargo / source | apt | apt | Flatpak |

## Installation

### Option 1: Debian/Ubuntu (.deb)

```bash
# Download the latest .deb from GitHub Releases
wget https://github.com/med260/debclip/releases/latest/download/debclip_2.0.0_amd64.deb

# Install
sudo dpkg -i debclip_2.0.0_amd64.deb
sudo apt-get install -f   # install missing deps

# First-time setup (run after login)
debclip setup
systemctl --user enable --now debclip-daemon
```

### Option 2: Build from source

```bash
# Prerequisites
sudo apt-get install -y cargo libgtk-4-dev pkg-config xclip xdotool

# Build and install
git clone https://github.com/med260/debclip.git
cd debclip
cargo build --release
sudo cp target/release/debclip /usr/local/bin/
```

### Option 3: cargo install

```bash
cargo install debclip
# Binary will be at ~/.cargo/bin/debclip
# Add to PATH if needed
```

## First-time setup

```bash
# 1. Register Super+V hotkey
debclip setup

# 2. Enable and start the background daemon
systemctl --user enable --now debclip-daemon
```

The daemon will also start automatically on login via the systemd user service.

## Usage

```bash
debclip daemon    # Start background clipboard monitor
debclip show      # Open clipboard history popup
debclip setup     # Register Super+V hotkey
debclip clear     # Clear all clipboard history
debclip status    # Show current status
```

Press **Super+V** to open the popup. Click an entry to paste it.

## Building the .deb package

```bash
# Install cargo-deb
cargo install cargo-deb

# Build
cargo deb

# Output: target/debian/debclip_2.0.0_amd64.deb
```

Requires: `cargo`, `libgtk-4-dev`, `pkg-config`

## Uninstall

```bash
# Remove systemd service
systemctl --user disable --now debclip-daemon

# Remove hotkey
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/ binding ''
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/ command ''
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/ name ''

# Remove binary
sudo dpkg -r debclip    # if installed via .deb
# or
sudo rm /usr/local/bin/debclip   # if installed manually
```

## Configuration

Config file at `~/.config/debclip/config.json`:

```json
{
  "max_history": 100,
  "poll_interval_ms": 500,
  "window_width": 400,
  "window_height": 500
}
```

---

[github.com/med260](https://github.com/med260)
