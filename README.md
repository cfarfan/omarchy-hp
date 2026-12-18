<div align="center">

# 💻 omarchy-hp

**Native Rust HP laptop hardware daemon, Hyprland per-app profile switcher, and Omarchy shell bar plugin.**

*A lightweight, Wayland-native replacement for HP Command Center / OMEN Gaming Hub on [Omarchy](https://omarchy.org/) (Arch Linux + Hyprland).*

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Built%20with-Rust-orange.svg?logo=rust)](Cargo.toml)
[![Wayland](https://img.shields.io/badge/Wayland-Hyprland-58E1FF.svg)](https://hypr.land/)
[![Omarchy](https://img.shields.io/badge/Omarchy-Shell%20Plugin-7D82D9.svg)](https://omarchy.org/)

</div>

---

## ✨ Why `omarchy-hp`?

HP does not ship **HP Command Center** or **OMEN Gaming Hub** for Linux. `omarchy-hp` brings native HP hardware control to Omarchy with a single **zero-dependency Rust binary** and an inline **Quickshell/QML Omarchy bar widget**:

- **⚡ Direct kernel sysfs** — talks straight to `hp-wmi` (`platform-profile`, `hwmon`, `tablet`), `cpufreq`, `amdgpu` DPM, `iio` (`accel_3d`), and `hwmon` sensors with real-time JSON push streaming (`omarchy-hp watch`) and zero external Rust crates.
- **🪟 Automatic per-app profiles on Hyprland** — switch thermal mode (`cool` / `quiet` / `balanced` / `performance`), fan max mode, CPU boost, CPU governor, and AMD GPU DPM automatically whenever window focus changes.
- **🎛️ 3-tab inline Omarchy bar popup** — live thermal mode + CPU temp in your bar, plus a compact theme-matching popup for **Power**, **Tuning**, **Device / x360**, and full **Profile CRUD**.
- **🔄 2-in-1 / x360 aware** — live Laptop/Tablet posture readout, 1-click Hyprland screen rotation (`0°` / `90°` / `180°` / `270°`), and optional accelerometer auto-rotation (`accel_3d`).

---

## 🏗️ Architecture

```mermaid
flowchart LR
    SYS["Linux Kernel sysfs\n(hp-wmi · cpufreq · amdgpu · iio · hwmon · BAT)"] <--> D["omarchy-hp daemon\n(Rust · systemd --user)"]
    H["Hyprland IPC\n(.socket2.sock · hyprctl)"] <--> D
    D <-->|Unix Socket JSON + watch| W["Omarchy Bar Widget\n(cfarfan.hp · QML)"]
    C["~/.config/omarchy-hp/config.toml"] --> D
```

---

## 🧩 Supported Hardware Features

| Subsystem | Interface | Capabilities |
| :--- | :--- | :--- |
| **Thermal Profiles** | `hp-wmi` `platform-profile` | Live switching across dynamically discovered profiles (`Cool`, `Quiet`, `Balanced`, `Performance`) |
| **Fan Control** | `hp-wmi` `hwmon` (`pwm1_enable`, `fan*_input`) | Toggle `Auto` (BIOS curve) vs `Max` (full speed) + live fan RPM when exposed |
| **CPU Tuning** | `cpufreq/boost` (`intel_pstate/no_turbo`), `scaling_governor` | Toggle CPU turbo boost (`Off` / `On`) and switch scaling governor (`powersave`, `schedutil`, `performance`) |
| **GPU Power (AMD)** | `amdgpu` `power_dpm_force_performance_level` | Switch AMD iGPU/dGPU DPM level (`Low`, `Auto`, `High`) |
| **x360 / Convertible** | `hp-wmi/tablet`, `iio` `accel_3d`, `hyprctl monitor` | Live `Laptop` / `Tablet` posture, manual `0°/90°/180°/270°` rotation, optional accelerometer auto-rotate |
| **Sensors & Battery** | `k10temp` / `coretemp`, `amdgpu`, `nvme`, `BAT*` | Live CPU, GPU, and NVMe temps, battery `%`, AC status, battery health `%`, optional `charge_control_end_threshold` |
| **Keyboard Backlight** | `/sys/class/leds/*kbd_backlight*` | Brightness control when exposed to Linux by the HP model |

> Tested live on the **HP ENVY x360 Convertible 13-ag0xxx** (AMD Ryzen + Radeon Vega iGPU).

---

## 🚀 Installation

### Prerequisites

- **Omarchy** (Arch Linux + Hyprland + `omarchy-shell`)
- **Rust toolchain** (`cargo` / `rustc`)
- **GTK4 + Libadwaita + PyGObject** (preinstalled on Omarchy, used only for the tiny non-resizable profile rename/create prompt)

### Quick Install

```bash
omarchy plugin add https://github.com/cfarfan/omarchy-hp.git --enable
~/.config/omarchy/plugins/cfarfan.hp/install.sh
```

The first command clones this repo as an Omarchy plugin and puts the widget on your bar. The widget
shows as offline until the second command builds and starts the daemon behind it.

> **Note:** Run `install.sh` as your regular user (do **not** prefix with `sudo`). It prompts for `sudo` internally only to install [tmpfiles/omarchy-hp.conf](tmpfiles/omarchy-hp.conf).

### Install from a clone

For development, or to keep the source somewhere else:

```bash
git clone https://github.com/cfarfan/omarchy-hp.git
cd omarchy-hp
./install.sh
```

Here the installer copies the widget (`manifest.json`, `BarWidget.qml`, `i18n/`) into
`~/.config/omarchy/plugins/cfarfan.hp`, replacing what is there, so make plugin changes in the clone.

What `install.sh` does:
1. Compiles `omarchy-hp` in release mode and installs it to `~/.local/bin/omarchy-hp` (plus `omarchy-hp-prompt`).
2. From a clone, copies the Omarchy bar plugin to `~/.config/omarchy/plugins/cfarfan.hp`; either way validates it and places it in the right section of your bar.
3. Installs [omarchy-hp.conf](tmpfiles/omarchy-hp.conf) for non-root `wheel` sysfs control.
4. Adds Hyprland shortcuts in `~/.config/hypr/bindings.lua` (`SUPER + ALT + H` popup, `SUPER + ALT + P` cycle thermal profile, `SUPER + ALT + F` toggle fan max). Skip with `--skip-keybinds`.
5. Installs `omarchy-hp.service` and (re)starts it, so a running daemon picks up the new binary.

### Updating

```bash
omarchy plugin update cfarfan.hp
~/.config/omarchy/plugins/cfarfan.hp/install.sh --skip-tmpfiles --skip-keybinds
```

The first command pulls the new version; the second rebuilds the daemon and restarts it. From a
clone, `git pull --ff-only` and run `./install.sh` again instead. If the widget still looks like the
old version afterwards, run `omarchy-restart-shell`.

The two `--skip-*` flags avoid the `sudo` prompt and a fresh `bindings.lua` backup on every update; drop them when a release changes [tmpfiles/omarchy-hp.conf](tmpfiles/omarchy-hp.conf) or the keybindings.

---

## 💻 CLI Reference

| Command | Description |
| :--- | :--- |
| `omarchy-hp daemon` | Run the hardware + Hyprland IPC daemon |
| `omarchy-hp status` | Print live hardware, sensors, and profiles as JSON |
| `omarchy-hp watch` | Stream real-time JSON updates whenever state changes |
| `omarchy-hp toggle-popup` | Toggle the Omarchy bar popup |
| `omarchy-hp set-perf <cool\|quiet\|balanced\|performance>` | Set HP thermal/power profile |
| `omarchy-hp next-perf [--notify]` | Cycle HP thermal/power profile |
| `omarchy-hp set-fan <auto\|max>` | Set HP fan mode (`auto` or `max`) |
| `omarchy-hp toggle-fan [--notify]` | Toggle HP fan max mode |
| `omarchy-hp set-boost <on\|off>` | Enable or disable CPU turbo boost |
| `omarchy-hp set-governor <schedutil\|powersave\|performance>` | Set CPU scaling governor |
| `omarchy-hp set-gpu-dpm <auto\|low\|high>` | Set AMD GPU DPM level |
| `omarchy-hp set-charge-limit <50..100>` | Set battery charge limit (if supported) |
| `omarchy-hp set-kbd-brightness <0..N>` | Set keyboard backlight level (if supported) |
| `omarchy-hp set-rotation <0\|90\|180\|270>` | Rotate internal display via Hyprland |
| `omarchy-hp set-auto-rotate <on\|off>` | Enable or disable x360 accelerometer rotation |
| `omarchy-hp set-profile <name\|auto>` | Pin a profile or return to Hyprland auto-switching |
| `omarchy-hp create-profile <name> [regex]` | Create a new per-app profile |
| `omarchy-hp rename-profile <old> <new>` | Rename an existing profile |
| `omarchy-hp delete-profile <name>` | Delete a profile |
| `omarchy-hp reload` | Reload `~/.config/omarchy-hp/config.toml` |

---

## 📄 License

Distributed under the **MIT License**. See [LICENSE](LICENSE) for details.
