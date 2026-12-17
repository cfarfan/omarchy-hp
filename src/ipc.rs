//! Unix socket JSON IPC protocol for omarchy-hp daemon, CLI, and Quickshell plugin.

use std::env;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use crate::json;
use crate::sysfs::HardwareSnapshot;
use crate::sysinfo::SystemInfo;

pub fn socket_path() -> PathBuf {
    let runtime = env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(runtime).join("omarchy-hp.sock")
}

#[derive(Debug)]
pub enum IpcRequest {
    Status,
    Watch,
    Reload,
    TogglePopup,
    SetPerf { mode: String },
    NextPerf,
    SetFan { max: bool },
    ToggleFan,
    SetBoost { enabled: bool },
    SetGovernor { governor: String },
    SetGpuDpm { level: String },
    SetChargeLimit { limit: u8 },
    SetKbdBrightness { level: u8 },
    StepKbdBrightness { delta: i8 },
    SetRotation { transform: u8 },
    SetAutoRotate { enabled: bool },
    SetProfile { name: String },
    CreateProfile { name: String, class_regex: String },
    RenameProfile { old_name: String, new_name: String },
    DeleteProfile { name: String },
    SetTempUnit { unit: String },
}

impl IpcRequest {
    pub fn to_json(&self) -> String {
        match self {
            Self::Status => r#"{"cmd":"status"}"#.into(),
            Self::Watch => r#"{"cmd":"watch"}"#.into(),
            Self::Reload => r#"{"cmd":"reload"}"#.into(),
            Self::TogglePopup => r#"{"cmd":"toggle_popup"}"#.into(),
            Self::SetPerf { mode } => {
                format!(r#"{{"cmd":"set_perf","mode":{}}}"#, json::escape_str(mode))
            }
            Self::NextPerf => r#"{"cmd":"next_perf"}"#.into(),
            Self::SetFan { max } => format!(r#"{{"cmd":"set_fan","max":{max}}}"#),
            Self::ToggleFan => r#"{"cmd":"toggle_fan"}"#.into(),
            Self::SetBoost { enabled } => format!(r#"{{"cmd":"set_boost","enabled":{enabled}}}"#),
            Self::SetGovernor { governor } => format!(
                r#"{{"cmd":"set_governor","governor":{}}}"#,
                json::escape_str(governor)
            ),
            Self::SetGpuDpm { level } => format!(
                r#"{{"cmd":"set_gpu_dpm","level":{}}}"#,
                json::escape_str(level)
            ),
            Self::SetChargeLimit { limit } => {
                format!(r#"{{"cmd":"set_charge_limit","limit":{limit}}}"#)
            }
            Self::SetKbdBrightness { level } => {
                format!(r#"{{"cmd":"set_kbd_brightness","level":{level}}}"#)
            }
            Self::StepKbdBrightness { delta } => {
                format!(r#"{{"cmd":"step_kbd_brightness","delta":{delta}}}"#)
            }
            Self::SetRotation { transform } => {
                format!(r#"{{"cmd":"set_rotation","transform":{transform}}}"#)
            }
            Self::SetAutoRotate { enabled } => {
                format!(r#"{{"cmd":"set_auto_rotate","enabled":{enabled}}}"#)
            }
            Self::SetProfile { name } => {
                format!(r#"{{"cmd":"set_profile","name":{}}}"#, json::escape_str(name))
            }
            Self::CreateProfile { name, class_regex } => format!(
                r#"{{"cmd":"create_profile","name":{},"class_regex":{}}}"#,
                json::escape_str(name),
                json::escape_str(class_regex)
            ),
            Self::RenameProfile { old_name, new_name } => format!(
                r#"{{"cmd":"rename_profile","old_name":{},"new_name":{}}}"#,
                json::escape_str(old_name),
                json::escape_str(new_name)
            ),
            Self::DeleteProfile { name } => format!(
                r#"{{"cmd":"delete_profile","name":{}}}"#,
                json::escape_str(name)
            ),
            Self::SetTempUnit { unit } => {
                format!(r#"{{"cmd":"set_temp_unit","unit":{}}}"#, json::escape_str(unit))
            }
        }
    }

    pub fn from_json(s: &str) -> Result<Self, String> {
        let cmd = json::get_str(s, "cmd").ok_or_else(|| "Missing cmd".to_string())?;
        match cmd.as_str() {
            "status" => Ok(Self::Status),
            "watch" => Ok(Self::Watch),
            "reload" => Ok(Self::Reload),
            "toggle_popup" => Ok(Self::TogglePopup),
            "set_perf" => Ok(Self::SetPerf {
                mode: json::get_str(s, "mode").ok_or("Missing mode")?,
            }),
            "next_perf" => Ok(Self::NextPerf),
            "set_fan" => Ok(Self::SetFan {
                max: json::get_bool(s, "max").ok_or("Missing max")?,
            }),
            "toggle_fan" => Ok(Self::ToggleFan),
            "set_boost" => Ok(Self::SetBoost {
                enabled: json::get_bool(s, "enabled").ok_or("Missing enabled")?,
            }),
            "set_governor" => Ok(Self::SetGovernor {
                governor: json::get_str(s, "governor").ok_or("Missing governor")?,
            }),
            "set_gpu_dpm" => Ok(Self::SetGpuDpm {
                level: json::get_str(s, "level").ok_or("Missing level")?,
            }),
            "set_charge_limit" => Ok(Self::SetChargeLimit {
                limit: json::get_i64(s, "limit").ok_or("Missing limit")? as u8,
            }),
            "set_kbd_brightness" => Ok(Self::SetKbdBrightness {
                level: json::get_i64(s, "level").ok_or("Missing level")? as u8,
            }),
            "step_kbd_brightness" => Ok(Self::StepKbdBrightness {
                delta: json::get_i64(s, "delta").ok_or("Missing delta")? as i8,
            }),
            "set_rotation" => Ok(Self::SetRotation {
                transform: (json::get_i64(s, "transform").ok_or("Missing transform")? % 4) as u8,
            }),
            "set_auto_rotate" => Ok(Self::SetAutoRotate {
                enabled: json::get_bool(s, "enabled").ok_or("Missing enabled")?,
            }),
            "set_profile" => Ok(Self::SetProfile {
                name: json::get_str(s, "name").ok_or("Missing name")?,
            }),
            "create_profile" => Ok(Self::CreateProfile {
                name: json::get_str(s, "name").ok_or("Missing name")?,
                class_regex: json::get_str(s, "class_regex").unwrap_or_default(),
            }),
            "rename_profile" => Ok(Self::RenameProfile {
                old_name: json::get_str(s, "old_name").ok_or("Missing old_name")?,
                new_name: json::get_str(s, "new_name").ok_or("Missing new_name")?,
            }),
            "delete_profile" => Ok(Self::DeleteProfile {
                name: json::get_str(s, "name").ok_or("Missing name")?,
            }),
            "set_temp_unit" => Ok(Self::SetTempUnit {
                unit: json::get_str(s, "unit").ok_or("Missing unit")?,
            }),
            other => Err(format!("Unknown cmd '{other}'")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DaemonStatus {
    pub popup_seq: u64,
    pub temp_unit: String,
    pub active_profile: String,
    pub manual_profile: bool,
    pub active_window_class: String,
    pub profiles: Vec<String>,
    pub open_windows: Vec<String>,
    pub auto_rotate: bool,
    pub hw: HardwareSnapshot,
    pub sysinfo: SystemInfo,
}

impl DaemonStatus {
    pub fn to_json(&self) -> String {
        let profiles_json: Vec<String> = self.profiles.iter().map(|s| json::escape_str(s)).collect();
        let windows_json: Vec<String> = self
            .open_windows
            .iter()
            .map(|s| json::escape_str(s))
            .collect();
        let choices_json: Vec<String> = self
            .hw
            .platform_choices
            .iter()
            .map(|s| json::escape_str(s))
            .collect();
        let govs_json: Vec<String> = self
            .hw
            .cpu_governors
            .iter()
            .map(|s| json::escape_str(s))
            .collect();

        format!(
            concat!(
                r#"{{"popup_seq":{},"temp_unit":{},"active_profile":{},"manual_profile":{},"active_window_class":{},"profiles":[{}],"open_windows":[{}],"#,
                r#""product_name":{},"platform_profile":{},"platform_choices":[{}],"#,
                r#""fan_max_available":{},"fan_max":{},"cpu_fan_rpm":{},"gpu_fan_rpm":{},"#,
                r#""cpu_boost":{},"cpu_governor":{},"cpu_governors":[{}],"gpu_dpm":{},"#,
                r#""battery_pct":{},"battery_status":{},"battery_health_pct":{},"ac_online":{},"charge_limit":{},"#,
                r#""kbd_brightness":{},"kbd_max_brightness":{},"#,
                r#""cpu_temp_c":{},"gpu_temp_c":{},"nvme_temp_c":{},"#,
                r#""tablet_mode":{},"accel_available":{},"auto_rotate":{},"screen_transform":{},"sysinfo":{}}}"#
            ),
            self.popup_seq,
            json::escape_str(&self.temp_unit),
            json::escape_str(&self.active_profile),
            self.manual_profile,
            json::escape_str(&self.active_window_class),
            profiles_json.join(","),
            windows_json.join(","),
            json::escape_str(&self.hw.product_name),
            json::escape_str(&self.hw.platform_profile),
            choices_json.join(","),
            self.hw.fan_max_available,
            self.hw.fan_max,
            json::opt_u32(self.hw.cpu_fan_rpm),
            json::opt_u32(self.hw.gpu_fan_rpm),
            json::opt_bool(self.hw.cpu_boost),
            json::opt_str(&self.hw.cpu_governor),
            govs_json.join(","),
            json::opt_str(&self.hw.gpu_dpm),
            json::opt_u8(self.hw.battery_pct),
            json::escape_str(&self.hw.battery_status),
            json::opt_u8(self.hw.battery_health_pct),
            json::opt_bool(self.hw.ac_online),
            json::opt_u8(self.hw.charge_limit),
            json::opt_u8(self.hw.kbd_brightness),
            self.hw.kbd_max_brightness,
            json::opt_i32(self.hw.cpu_temp_c),
            json::opt_i32(self.hw.gpu_temp_c),
            json::opt_i32(self.hw.nvme_temp_c),
            json::opt_bool(self.hw.tablet_mode),
            self.hw.accel_available,
            self.auto_rotate,
            self.hw.screen_transform,
            self.sysinfo.to_json(),
        )
    }
}

pub struct IpcResponse {
    pub ok: bool,
    pub error: Option<String>,
    pub status: Option<DaemonStatus>,
}

impl IpcResponse {
    pub fn to_json(&self) -> String {
        let err = match &self.error {
            Some(e) => json::escape_str(e),
            None => "null".into(),
        };
        let status = match &self.status {
            Some(s) => s.to_json(),
            None => "null".into(),
        };
        format!(r#"{{"ok":{},"error":{},"status":{}}}"#, self.ok, err, status)
    }
}

pub fn send_request_raw(req: &IpcRequest) -> Result<String, String> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path).map_err(|e| {
        format!(
            "Cannot connect to omarchy-hp daemon at {}: {e}",
            path.display()
        )
    })?;
    let line = req.to_json();
    writeln!(stream, "{line}").map_err(|e| format!("IPC write failed: {e}"))?;
    let mut reader = BufReader::new(stream);
    let mut resp = String::new();
    reader
        .read_line(&mut resp)
        .map_err(|e| format!("IPC read failed: {e}"))?;
    Ok(resp.trim().to_string())
}

pub fn run_watch_client() -> Result<(), String> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path).map_err(|e| {
        format!(
            "Cannot connect to omarchy-hp daemon at {}: {e}",
            path.display()
        )
    })?;
    writeln!(stream, "{}", IpcRequest::Watch.to_json())
        .map_err(|e| format!("IPC write failed: {e}"))?;
    let reader = BufReader::new(stream);
    let mut stdout = std::io::stdout();
    for line in reader.lines() {
        let line = line.map_err(|e| format!("Watch read failed: {e}"))?;
        if !line.trim().is_empty() {
            let _ = writeln!(stdout, "{line}");
            let _ = stdout.flush();
        }
    }
    Ok(())
}
