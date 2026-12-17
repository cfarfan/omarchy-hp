mod config;
mod hyprland;
mod ipc;
mod json;
mod sysfs;
mod sysinfo;

use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use config::{AppConfig, AppProfile};
use ipc::{
    DaemonStatus, IpcRequest, IpcResponse, run_watch_client, send_request_raw, socket_path,
};
use sysfs::HardwareSnapshot;
use sysinfo::SystemInfo;

struct DaemonState {
    config: AppConfig,
    popup_seq: u64,
    active_profile: String,
    manual_profile: Option<String>,
    active_window_class: String,
    auto_rotate: bool,
    screen_transform: u8,
    hw: HardwareSnapshot,
    sysinfo: SystemInfo,
    watchers: Vec<UnixStream>,
    last_sensor_poll: Instant,
}

impl DaemonState {
    fn new(config: AppConfig) -> Self {
        let auto_rotate = config.default.auto_rotate.unwrap_or(false);
        let screen_transform = hyprland::get_monitor_transform().unwrap_or(0);
        let hw = sysfs::read_hardware_snapshot(screen_transform);
        let sysinfo = sysinfo::collect(true);

        let mut st = Self {
            config,
            popup_seq: 0,
            active_profile: "default".into(),
            manual_profile: None,
            active_window_class: String::new(),
            auto_rotate,
            screen_transform,
            hw,
            sysinfo,
            watchers: Vec::new(),
            last_sensor_poll: Instant::now(),
        };
        st.apply_active_profile();
        st
    }

    fn refresh_hw(&mut self) {
        if let Some(t) = hyprland::get_monitor_transform() {
            self.screen_transform = t;
        }
        self.hw = sysfs::read_hardware_snapshot(self.screen_transform);
        self.sysinfo = sysinfo::collect(true);
        self.last_sensor_poll = Instant::now();
    }

    fn status(&self) -> DaemonStatus {
        let temp_unit = self
            .config
            .default
            .temp_unit
            .as_deref()
            .filter(|u| *u == "f")
            .unwrap_or("c")
            .to_string();
        DaemonStatus {
            popup_seq: self.popup_seq,
            temp_unit,
            active_profile: self.active_profile.clone(),
            manual_profile: self.manual_profile.is_some(),
            active_window_class: self.active_window_class.clone(),
            profiles: self.config.profile_names(),
            open_windows: hyprland::list_open_window_classes(),
            auto_rotate: self.auto_rotate,
            hw: self.hw.clone(),
            sysinfo: self.sysinfo.clone(),
        }
    }

    fn broadcast(&mut self) {
        if self.watchers.is_empty() {
            return;
        }
        let resp = IpcResponse {
            ok: true,
            error: None,
            status: Some(self.status()),
        };
        let payload = format!("{}\n", resp.to_json());
        self.watchers
            .retain_mut(|stream| stream.write_all(payload.as_bytes()).is_ok());
    }

    fn add_watcher(&mut self, mut stream: UnixStream) {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
        let resp = IpcResponse {
            ok: true,
            error: None,
            status: Some(self.status()),
        };
        if writeln!(stream, "{}", resp.to_json()).is_ok() {
            self.watchers.push(stream);
        }
    }

    fn apply_active_profile(&mut self) {
        let eff = self.config.effective_settings(&self.active_profile);

        if let Some(ref perf) = eff.platform_profile {
            let _ = sysfs::set_platform_profile(perf);
        }
        if let Some(max) = eff.fan_max {
            let _ = sysfs::set_fan_max(max);
        }
        if let Some(boost) = eff.cpu_boost {
            let _ = sysfs::set_cpu_boost(boost);
        }
        if let Some(ref gov) = eff.cpu_governor {
            let _ = sysfs::set_cpu_governor(gov);
        }
        if let Some(ref dpm) = eff.gpu_dpm {
            let _ = sysfs::set_gpu_dpm(dpm);
        }
        if let Some(limit) = eff.charge_limit {
            let _ = sysfs::set_charge_limit(limit);
        }
        if let Some(br) = eff.kbd_brightness {
            let _ = sysfs::set_kbd_brightness(br);
        }
        if let Some(ar) = eff.auto_rotate {
            self.auto_rotate = ar;
        }

        self.refresh_hw();
    }

    fn on_window_changed(&mut self, class: String) {
        if self.active_window_class == class {
            return;
        }
        self.active_window_class = class.clone();
        if self.manual_profile.is_some() {
            self.broadcast();
            return;
        }
        let target = self
            .config
            .match_window_class(&class)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "default".into());
        if target != self.active_profile {
            self.active_profile = target;
            self.apply_active_profile();
        }
        self.broadcast();
    }

    fn poll_auto_rotate(&mut self) -> bool {
        if !self.auto_rotate || !self.hw.accel_available {
            return false;
        }
        if let Some(target) = sysfs::detect_accel_transform() {
            if target != self.screen_transform && hyprland::set_monitor_transform(target).is_ok() {
                self.screen_transform = target;
                self.hw.screen_transform = target;
                return true;
            }
        }
        false
    }

    fn handle_request(&mut self, req: IpcRequest) -> IpcResponse {
        let mut changed = false;
        let result: Result<(), String> = match req {
            IpcRequest::Status => {
                self.refresh_hw();
                Ok(())
            }
            IpcRequest::Watch => Ok(()),
            IpcRequest::Reload => {
                self.config = AppConfig::load_or_create();
                self.apply_active_profile();
                changed = true;
                Ok(())
            }
            IpcRequest::TogglePopup => {
                self.popup_seq = self.popup_seq.wrapping_add(1);
                self.refresh_hw();
                changed = true;
                Ok(())
            }
            IpcRequest::SetPerf { mode } => {
                let res = sysfs::set_platform_profile(&mode);
                if res.is_ok() {
                    let norm = sysfs::get_platform_profile().0;
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.platform_profile = Some(norm);
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::NextPerf => {
                let (cur, choices) = sysfs::get_platform_profile();
                let next = if choices.is_empty() {
                    "balanced".to_string()
                } else {
                    let idx = choices.iter().position(|c| c == &cur).unwrap_or(0);
                    choices[(idx + 1) % choices.len()].clone()
                };
                let res = sysfs::set_platform_profile(&next);
                if res.is_ok() {
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.platform_profile = Some(next);
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::SetFan { max } => {
                let res = sysfs::set_fan_max(max);
                if res.is_ok() {
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.fan_max = Some(max);
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::ToggleFan => {
                let next = !self.hw.fan_max;
                let res = sysfs::set_fan_max(next);
                if res.is_ok() {
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.fan_max = Some(next);
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::SetBoost { enabled } => {
                let res = sysfs::set_cpu_boost(enabled);
                if res.is_ok() {
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.cpu_boost = Some(enabled);
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::SetGovernor { governor } => {
                let res = sysfs::set_cpu_governor(&governor);
                if res.is_ok() {
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.cpu_governor = Some(governor.trim().to_ascii_lowercase());
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::SetGpuDpm { level } => {
                let res = sysfs::set_gpu_dpm(&level);
                if res.is_ok() {
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.gpu_dpm = Some(level.trim().to_ascii_lowercase());
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::SetChargeLimit { limit } => {
                let res = sysfs::set_charge_limit(limit);
                if res.is_ok() {
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.charge_limit = Some(limit.clamp(50, 100));
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::SetKbdBrightness { level } => {
                let res = sysfs::set_kbd_brightness(level);
                if res.is_ok() {
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.kbd_brightness = Some(level.min(self.hw.kbd_max_brightness));
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::StepKbdBrightness { delta } => {
                let cur = sysfs::get_kbd_brightness().0.unwrap_or(0) as i16;
                let max = self.hw.kbd_max_brightness as i16;
                let next = (cur + delta as i16).clamp(0, max) as u8;
                let res = sysfs::set_kbd_brightness(next);
                if res.is_ok() {
                    if let Some(s) = self.config.settings_mut(&self.active_profile) {
                        s.kbd_brightness = Some(next);
                    }
                    let _ = self.config.save();
                    self.refresh_hw();
                    changed = true;
                }
                res
            }
            IpcRequest::SetRotation { transform } => {
                let t = transform % 4;
                let res = hyprland::set_monitor_transform(t);
                if res.is_ok() {
                    self.auto_rotate = false;
                    self.screen_transform = t;
                    self.hw.screen_transform = t;
                    self.config.default.auto_rotate = Some(false);
                    let _ = self.config.save();
                    changed = true;
                }
                res
            }
            IpcRequest::SetAutoRotate { enabled } => {
                self.auto_rotate = enabled;
                self.config.default.auto_rotate = Some(enabled);
                let _ = self.config.save();
                if enabled {
                    let _ = self.poll_auto_rotate();
                }
                changed = true;
                Ok(())
            }
            IpcRequest::SetProfile { name } => {
                if name.eq_ignore_ascii_case("auto") {
                    self.manual_profile = None;
                    let target = self
                        .config
                        .match_window_class(&self.active_window_class)
                        .map(|p| p.name.clone())
                        .unwrap_or_else(|| "default".into());
                    self.active_profile = target;
                    self.apply_active_profile();
                    changed = true;
                    Ok(())
                } else if name.eq_ignore_ascii_case("default")
                    || self
                        .config
                        .profiles
                        .iter()
                        .any(|p| p.name.eq_ignore_ascii_case(&name))
                {
                    let canonical = if name.eq_ignore_ascii_case("default") {
                        "default".to_string()
                    } else {
                        self.config
                            .profiles
                            .iter()
                            .find(|p| p.name.eq_ignore_ascii_case(&name))
                            .map(|p| p.name.clone())
                            .unwrap_or(name)
                    };
                    self.manual_profile = Some(canonical.clone());
                    self.active_profile = canonical;
                    self.apply_active_profile();
                    changed = true;
                    Ok(())
                } else {
                    Err(format!("Profile '{name}' not found"))
                }
            }
            IpcRequest::CreateProfile { name, class_regex } => {
                let clean = name.trim().to_string();
                if clean.is_empty()
                    || clean.eq_ignore_ascii_case("default")
                    || clean.eq_ignore_ascii_case("auto")
                {
                    Err("Invalid profile name".into())
                } else if self
                    .config
                    .profiles
                    .iter()
                    .any(|p| p.name.eq_ignore_ascii_case(&clean))
                {
                    Err(format!("Profile '{clean}' already exists"))
                } else {
                    self.config.profiles.push(AppProfile {
                        name: clean.clone(),
                        class_pattern: class_regex,
                        settings: self.config.effective_settings(&self.active_profile),
                    });
                    let _ = self.config.save();
                    self.manual_profile = Some(clean.clone());
                    self.active_profile = clean;
                    changed = true;
                    Ok(())
                }
            }
            IpcRequest::RenameProfile { old_name, new_name } => {
                let clean = new_name.trim().to_string();
                if clean.is_empty() || old_name.eq_ignore_ascii_case("default") {
                    Err("Cannot rename default profile or use empty name".into())
                } else if let Some(p) = self
                    .config
                    .profiles
                    .iter_mut()
                    .find(|p| p.name.eq_ignore_ascii_case(&old_name))
                {
                    p.name = clean.clone();
                    if self.active_profile.eq_ignore_ascii_case(&old_name) {
                        self.active_profile = clean.clone();
                    }
                    if self
                        .manual_profile
                        .as_deref()
                        .map(|m| m.eq_ignore_ascii_case(&old_name))
                        .unwrap_or(false)
                    {
                        self.manual_profile = Some(clean);
                    }
                    let _ = self.config.save();
                    changed = true;
                    Ok(())
                } else {
                    Err(format!("Profile '{old_name}' not found"))
                }
            }
            IpcRequest::DeleteProfile { name } => {
                if name.eq_ignore_ascii_case("default") {
                    Err("Cannot delete default profile".into())
                } else {
                    let before = self.config.profiles.len();
                    self.config
                        .profiles
                        .retain(|p| !p.name.eq_ignore_ascii_case(&name));
                    if self.config.profiles.len() == before {
                        Err(format!("Profile '{name}' not found"))
                    } else {
                        if self.active_profile.eq_ignore_ascii_case(&name) {
                            self.manual_profile = None;
                            self.active_profile = "default".into();
                            self.apply_active_profile();
                        }
                        let _ = self.config.save();
                        changed = true;
                        Ok(())
                    }
                }
            }
            IpcRequest::SetTempUnit { unit } => {
                let norm = match unit.trim().to_ascii_lowercase().as_str() {
                    "f" | "fahrenheit" => "f",
                    "c" | "celsius" => "c",
                    other => {
                        return IpcResponse {
                            ok: false,
                            error: Some(format!("Unknown temp unit '{other}' (use c or f)")),
                            status: None,
                        };
                    }
                };
                self.config.default.temp_unit = Some(norm.to_string());
                let _ = self.config.save();
                changed = true;
                Ok(())
            }
        };

        if changed {
            self.broadcast();
        }

        match result {
            Ok(()) => IpcResponse {
                ok: true,
                error: None,
                status: Some(self.status()),
            },
            Err(e) => IpcResponse {
                ok: false,
                error: Some(e),
                status: None,
            },
        }
    }
}

fn run_daemon() -> Result<(), String> {
    let sock_path = socket_path();
    let _ = fs::remove_file(&sock_path);
    let listener = UnixListener::bind(&sock_path)
        .map_err(|e| format!("Failed to bind {}: {e}", sock_path.display()))?;

    let config = AppConfig::load_or_create();
    let state = Arc::new(Mutex::new(DaemonState::new(config)));

    // Hyprland active-window listener
    let (win_tx, win_rx) = mpsc::channel();
    hyprland::spawn_window_listener(win_tx);
    {
        let state = Arc::clone(&state);
        thread::spawn(move || {
            for ev in win_rx {
                if let Ok(mut st) = state.lock() {
                    st.on_window_changed(ev.class);
                }
            }
        });
    }

    // Periodic telemetry & x360 accelerometer auto-rotate poll
    {
        let state = Arc::clone(&state);
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(2));
            if let Ok(mut st) = state.lock() {
                let rotated = st.poll_auto_rotate();
                if rotated {
                    st.broadcast();
                } else if !st.watchers.is_empty()
                    && st.last_sensor_poll.elapsed() >= Duration::from_secs(3)
                {
                    st.refresh_hw();
                    st.broadcast();
                }
            }
        });
    }

    eprintln!("omarchy-hp daemon listening on {}", sock_path.display());

    for stream in listener.incoming().flatten() {
        let state = Arc::clone(&state);
        thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
                return;
            }
            let stream = reader.into_inner();
            let req = match IpcRequest::from_json(line.trim()) {
                Ok(r) => r,
                Err(e) => {
                    let resp = IpcResponse {
                        ok: false,
                        error: Some(e),
                        status: None,
                    };
                    let mut s = stream;
                    let _ = writeln!(s, "{}", resp.to_json());
                    return;
                }
            };

            if matches!(req, IpcRequest::Watch) {
                if let Ok(mut st) = state.lock() {
                    st.add_watcher(stream);
                }
                return;
            }

            let resp = match state.lock() {
                Ok(mut st) => st.handle_request(req),
                Err(_) => IpcResponse {
                    ok: false,
                    error: Some("Daemon lock poisoned".into()),
                    status: None,
                },
            };
            let mut s = stream;
            let _ = writeln!(s, "{}", resp.to_json());
        });
    }

    Ok(())
}

fn print_usage() {
    eprintln!(
        "Usage: omarchy-hp <command> [args]

Commands:
  daemon                                          Run background daemon
  status                                          Print live hardware & profile state as JSON
  watch                                           Stream live JSON updates
  reload                                          Reload ~/.config/omarchy-hp/config.toml
  toggle-popup                                    Toggle the Omarchy bar popup
  set-perf <cool|quiet|balanced|performance>      Set HP thermal/power profile
  next-perf [--notify]                            Cycle HP thermal/power profile
  set-fan <auto|max>                              Set HP fan mode (auto BIOS curve or full speed)
  toggle-fan [--notify]                           Toggle HP fan max mode
  set-boost <on|off>                              Enable or disable CPU turbo boost
  set-governor <schedutil|powersave|performance>  Set CPU scaling governor
  set-gpu-dpm <auto|low|high>                     Set AMD GPU DPM performance level
  set-charge-limit <50..100>                      Set battery charge limit (if supported)
  set-kbd-brightness <0..N>                       Set keyboard backlight (if supported)
  step-kbd-brightness <+1|-1>                     Step keyboard backlight
  set-rotation <0|90|180|270>                     Rotate internal display (Hyprland)
  set-auto-rotate <on|off>                        Enable or disable x360 accelerometer rotation
  set-profile <name|auto>                         Switch profile or return to auto window matching
  create-profile <name> [regex]                   Create a per-app profile
  rename-profile <old> <new>                      Rename a profile
  delete-profile <name>                           Delete a profile"
    );
}

fn parse_on_off(s: Option<&str>) -> Option<bool> {
    match s?.trim().to_ascii_lowercase().as_str() {
        "on" | "true" | "1" | "max" => Some(true),
        "off" | "false" | "0" | "auto" => Some(false),
        _ => None,
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(|s| s.as_str()) else {
        print_usage();
        std::process::exit(1);
    };

    if cmd == "daemon" {
        if let Err(e) = run_daemon() {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
        return;
    }

    if cmd == "watch" {
        if let Err(e) = run_watch_client() {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
        return;
    }

    let notify = args.iter().any(|a| a == "--notify");
    let pos_args: Vec<String> = args
        .iter()
        .filter(|a| a.as_str() != "--notify")
        .cloned()
        .collect();

    let req = match cmd {
        "status" => IpcRequest::Status,
        "reload" => IpcRequest::Reload,
        "toggle-popup" => IpcRequest::TogglePopup,
        "set-perf" => IpcRequest::SetPerf {
            mode: pos_args.get(1).cloned().unwrap_or_default(),
        },
        "next-perf" => IpcRequest::NextPerf,
        "set-fan" => IpcRequest::SetFan {
            max: parse_on_off(pos_args.get(1).map(|s| s.as_str())).unwrap_or(false),
        },
        "toggle-fan" => IpcRequest::ToggleFan,
        "set-boost" => IpcRequest::SetBoost {
            enabled: parse_on_off(pos_args.get(1).map(|s| s.as_str())).unwrap_or(true),
        },
        "set-governor" => IpcRequest::SetGovernor {
            governor: pos_args.get(1).cloned().unwrap_or_else(|| "schedutil".into()),
        },
        "set-gpu-dpm" => IpcRequest::SetGpuDpm {
            level: pos_args.get(1).cloned().unwrap_or_else(|| "auto".into()),
        },
        "set-charge-limit" => IpcRequest::SetChargeLimit {
            limit: pos_args.get(1).and_then(|s| s.parse().ok()).unwrap_or(80),
        },
        "set-kbd-brightness" => IpcRequest::SetKbdBrightness {
            level: pos_args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1),
        },
        "step-kbd-brightness" => IpcRequest::StepKbdBrightness {
            delta: pos_args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1),
        },
        "set-rotation" => {
            let transform = match pos_args.get(1).map(|s| s.as_str()).unwrap_or("0") {
                "0" | "normal" => 0,
                "1" | "90" => 1,
                "2" | "180" | "inverted" => 2,
                "3" | "270" => 3,
                _ => 0,
            };
            IpcRequest::SetRotation { transform }
        }
        "set-auto-rotate" => IpcRequest::SetAutoRotate {
            enabled: parse_on_off(pos_args.get(1).map(|s| s.as_str())).unwrap_or(false),
        },
        "set-profile" => IpcRequest::SetProfile {
            name: pos_args.get(1).cloned().unwrap_or_else(|| "auto".into()),
        },
        "create-profile" => IpcRequest::CreateProfile {
            name: pos_args.get(1).cloned().unwrap_or_default(),
            class_regex: pos_args.get(2).cloned().unwrap_or_default(),
        },
        "rename-profile" => IpcRequest::RenameProfile {
            old_name: pos_args.get(1).cloned().unwrap_or_default(),
            new_name: pos_args.get(2).cloned().unwrap_or_default(),
        },
        "delete-profile" => IpcRequest::DeleteProfile {
            name: pos_args.get(1).cloned().unwrap_or_default(),
        },
        "set-temp-unit" => IpcRequest::SetTempUnit {
            unit: pos_args.get(1).cloned().unwrap_or_else(|| "c".into()),
        },
        "-h" | "--help" | "help" => {
            print_usage();
            return;
        }
        other => {
            eprintln!("Unknown command: {other}");
            print_usage();
            std::process::exit(1);
        }
    };

    match send_request_raw(&req) {
        Ok(resp) => {
            if notify {
                send_desktop_notification(cmd, &resp);
            }
            println!("{resp}");
        }
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}

fn send_desktop_notification(cmd: &str, resp_json: &str) {
    let (title, body) = match cmd {
        "next-perf" | "set-perf" => {
            let val = json::get_str(resp_json, "platform_profile").unwrap_or_default();
            ("HP Thermal Profile", val)
        }
        "toggle-fan" | "set-fan" => {
            let max = json::get_bool(resp_json, "fan_max").unwrap_or(false);
            ("HP Fan Mode", if max { "Max Speed" } else { "Auto" }.into())
        }
        _ => return,
    };
    if !body.is_empty() {
        let _ = std::process::Command::new("notify-send")
            .args(["-t", "2000", title, &body])
            .status();
    }
}
