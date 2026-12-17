use std::env;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::Duration;

use crate::json;

#[derive(Debug, Clone)]
pub struct WindowEvent {
    pub class: String,
    #[allow(dead_code)]
    pub title: String,
}

fn hyprland_event_socket() -> Option<PathBuf> {
    let sig = env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let runtime = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let path = PathBuf::from(runtime)
        .join("hypr")
        .join(sig)
        .join(".socket2.sock");
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

pub fn spawn_window_listener(tx: Sender<WindowEvent>) {
    thread::spawn(move || loop {
        let Some(sock_path) = hyprland_event_socket() else {
            thread::sleep(Duration::from_secs(2));
            continue;
        };

        let Ok(stream) = UnixStream::connect(&sock_path) else {
            thread::sleep(Duration::from_secs(2));
            continue;
        };

        let reader = BufReader::new(stream);
        for line in reader.lines().map_while(Result::ok) {
            if let Some(rest) = line.strip_prefix("activewindow>>") {
                let (class, title) = rest.split_once(',').unwrap_or((rest, ""));
                let _ = tx.send(WindowEvent {
                    class: class.to_string(),
                    title: title.to_string(),
                });
            }
        }

        thread::sleep(Duration::from_secs(1));
    });
}

pub fn list_open_window_classes() -> Vec<String> {
    let Ok(out) = Command::new("hyprctl").args(["clients", "-j"]).output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut classes = json::extract_all_strings(&text, "class");
    classes.retain(|c| !c.trim().is_empty());
    classes.sort();
    classes.dedup();
    classes
}

/// Detect the primary built-in laptop panel name (e.g. `eDP-1`) from Hyprland.
pub fn internal_monitor_name() -> String {
    if let Ok(out) = Command::new("hyprctl").args(["monitors", "-j"]).output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for name in json::extract_all_strings(&text, "name") {
                if name.starts_with("eDP") || name.starts_with("LVDS") || name.starts_with("DSI") {
                    return name;
                }
            }
        }
    }
    "eDP-1".to_string()
}

/// Read the current Hyprland monitor transform (0=normal, 1=90°, 2=180°, 3=270°) for the internal panel.
pub fn get_monitor_transform() -> Option<u8> {
    let out = Command::new("hyprctl").args(["monitors", "-j"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let target = internal_monitor_name();
    let needle = format!("\"name\": \"{}\"", target);
    let pos = text
        .find(&needle)
        .or_else(|| text.find(&format!("\"name\":\"{}\"", target)))?;
    let slice = &text[pos..];
    let t = json::get_i64(slice, "transform")?;
    Some((t.clamp(0, 3)) as u8)
}

/// Rotate the internal laptop panel in Hyprland (transform 0=0°, 1=90°, 2=180°, 3=270°).
pub fn set_monitor_transform(transform: u8) -> Result<(), String> {
    let t = transform % 4;
    let mon = internal_monitor_name();
    let arg = format!("{mon},preferred,auto,auto,transform,{t}");
    let out = Command::new("hyprctl")
        .args(["keyword", "monitor", &arg])
        .output()
        .map_err(|e| format!("Failed to invoke hyprctl: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("hyprctl monitor failed: {}", err.trim()));
    }
    Ok(())
}
