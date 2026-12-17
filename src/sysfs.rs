//! Direct Linux sysfs driver for HP laptops (hp-wmi platform-profile, fan max mode,
//! CPU boost & governor, AMD GPU DPM, x360 tablet mode & IIO accelerometer, hwmon sensors,
//! battery health/charge limit, and optional keyboard backlight).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct HardwareSnapshot {
    pub product_name: String,
    pub platform_profile: String,
    pub platform_choices: Vec<String>,
    pub fan_max_available: bool,
    pub fan_max: bool,
    pub cpu_fan_rpm: Option<u32>,
    pub gpu_fan_rpm: Option<u32>,
    pub cpu_boost: Option<bool>,
    pub cpu_governor: Option<String>,
    pub cpu_governors: Vec<String>,
    pub gpu_dpm: Option<String>,
    pub battery_pct: Option<u8>,
    pub battery_status: String,
    pub battery_health_pct: Option<u8>,
    pub ac_online: Option<bool>,
    pub charge_limit: Option<u8>,
    pub kbd_brightness: Option<u8>,
    pub kbd_max_brightness: u8,
    pub cpu_temp_c: Option<i32>,
    pub gpu_temp_c: Option<i32>,
    pub nvme_temp_c: Option<i32>,
    pub tablet_mode: Option<bool>,
    pub accel_available: bool,
    pub screen_transform: u8,
}

fn read_trim(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn read_i32(path: &Path) -> Option<i32> {
    read_trim(path)?.parse::<i32>().ok()
}

fn read_f64(path: &Path) -> Option<f64> {
    read_trim(path)?.parse::<f64>().ok()
}

fn write_sysfs(path: &Path, val: &str) -> Result<(), String> {
    fs::write(path, val).map_err(|e| format!("Failed writing '{val}' to {}: {e}", path.display()))
}

pub fn product_name() -> String {
    let raw = read_trim(Path::new("/sys/class/dmi/id/product_name"))
        .unwrap_or_else(|| "HP Laptop".to_string());
    // Strip trailing "xxx" / overly verbose "Convertible" suffix for compact header display
    raw.replace(" Convertible", "")
}

fn find_platform_profile_dir() -> Option<PathBuf> {
    let base = Path::new("/sys/devices/platform/hp-wmi/platform-profile");
    if let Ok(rd) = fs::read_dir(base) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.join("profile").exists() {
                return Some(p);
            }
        }
    }
    let acpi = Path::new("/sys/firmware/acpi/platform_profile");
    if acpi.exists() {
        return Some(PathBuf::from("/sys/firmware/acpi"));
    }
    None
}

pub fn get_platform_profile() -> (String, Vec<String>) {
    let Some(dir) = find_platform_profile_dir() else {
        return (
            "balanced".into(),
            vec![
                "cool".into(),
                "quiet".into(),
                "balanced".into(),
                "performance".into(),
            ],
        );
    };
    let (prof_path, choices_path) = if dir.join("profile").exists() {
        (dir.join("profile"), dir.join("choices"))
    } else {
        (
            dir.join("platform_profile"),
            dir.join("platform_profile_choices"),
        )
    };
    let current = read_trim(&prof_path).unwrap_or_else(|| "balanced".into());
    let choices: Vec<String> = read_trim(&choices_path)
        .unwrap_or_else(|| "cool quiet balanced performance".into())
        .split_whitespace()
        .map(String::from)
        .collect();
    (current, choices)
}

pub fn set_platform_profile(name: &str) -> Result<(), String> {
    let lower = name.trim().to_ascii_lowercase();
    let norm = match lower.as_str() {
        "cool" => "cool",
        "quiet" | "silent" | "low-power" => "quiet",
        "balanced" | "normal" | "default" => "balanced",
        "performance" | "perf" | "turbo" => "performance",
        other => other,
    };
    let (_, choices) = get_platform_profile();
    if !choices.is_empty() && !choices.iter().any(|c| c == norm) {
        return Err(format!(
            "Unsupported platform profile '{norm}' (available: {})",
            choices.join(", ")
        ));
    }
    let dir = find_platform_profile_dir()
        .ok_or_else(|| "HP platform_profile sysfs not found".to_string())?;
    let prof_path = if dir.join("profile").exists() {
        dir.join("profile")
    } else {
        dir.join("platform_profile")
    };
    write_sysfs(&prof_path, norm)
}

fn find_hwmon_by_name(target: &str) -> Option<PathBuf> {
    let rd = fs::read_dir("/sys/class/hwmon").ok()?;
    for entry in rd.flatten() {
        let p = entry.path();
        if read_trim(&p.join("name")).as_deref() == Some(target) {
            return Some(p);
        }
    }
    None
}

/// Read HP WMI fan state (`pwm1_enable`: 0 = Max/Full Speed, 2 = Auto) and optional RPMs.
pub fn get_fan_info() -> (bool, bool, Option<u32>, Option<u32>) {
    let Some(dir) = find_hwmon_by_name("hp") else {
        return (false, false, None, None);
    };
    let pwm_path = dir.join("pwm1_enable");
    let (avail, max) = match read_i32(&pwm_path) {
        Some(v) => (true, v == 0),
        None => (false, false),
    };
    let f1 = read_i32(&dir.join("fan1_input")).map(|v| v.max(0) as u32);
    let f2 = read_i32(&dir.join("fan2_input")).map(|v| v.max(0) as u32);
    (avail, max, f1, f2)
}

pub fn set_fan_max(max_speed: bool) -> Result<(), String> {
    let dir = find_hwmon_by_name("hp").ok_or_else(|| "HP hwmon fan interface not found".to_string())?;
    let path = dir.join("pwm1_enable");
    if !path.exists() {
        return Err("HP fan pwm1_enable not supported".to_string());
    }
    // hp-wmi: 0 = max fan speed, 2 = auto BIOS control
    write_sysfs(&path, if max_speed { "0" } else { "2" })
}

pub fn get_cpu_boost() -> Option<bool> {
    let amd_path = Path::new("/sys/devices/system/cpu/cpufreq/boost");
    if let Some(v) = read_i32(amd_path) {
        return Some(v != 0);
    }
    let intel_path = Path::new("/sys/devices/system/cpu/intel_pstate/no_turbo");
    if let Some(v) = read_i32(intel_path) {
        return Some(v == 0);
    }
    None
}

pub fn set_cpu_boost(enabled: bool) -> Result<(), String> {
    let amd_path = Path::new("/sys/devices/system/cpu/cpufreq/boost");
    if amd_path.exists() {
        return write_sysfs(amd_path, if enabled { "1" } else { "0" });
    }
    let intel_path = Path::new("/sys/devices/system/cpu/intel_pstate/no_turbo");
    if intel_path.exists() {
        return write_sysfs(intel_path, if enabled { "0" } else { "1" });
    }
    Err("CPU boost sysfs not supported".to_string())
}

pub fn get_cpu_governor() -> (Option<String>, Vec<String>) {
    let base = Path::new("/sys/devices/system/cpu/cpu0/cpufreq");
    let cur = read_trim(&base.join("scaling_governor"));
    let avail: Vec<String> = read_trim(&base.join("scaling_available_governors"))
        .unwrap_or_default()
        .split_whitespace()
        .map(String::from)
        .collect();
    (cur, avail)
}

pub fn set_cpu_governor(gov: &str) -> Result<(), String> {
    let clean = gov.trim().to_ascii_lowercase();
    let (_, avail) = get_cpu_governor();
    if !avail.is_empty() && !avail.iter().any(|g| g == &clean) {
        return Err(format!(
            "Unsupported CPU governor '{clean}' (available: {})",
            avail.join(", ")
        ));
    }
    let rd = fs::read_dir("/sys/devices/system/cpu")
        .map_err(|e| format!("Failed reading /sys/devices/system/cpu: {e}"))?;
    let mut wrote = false;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if let Some(rest) = name.strip_prefix("cpu") {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) {
                let p = entry.path().join("cpufreq/scaling_governor");
                if p.exists() {
                    write_sysfs(&p, &clean)?;
                    wrote = true;
                }
            }
        }
    }
    if !wrote {
        return Err("No cpufreq scaling_governor files found".to_string());
    }
    Ok(())
}

fn find_amdgpu_dpm_path() -> Option<PathBuf> {
    let rd = fs::read_dir("/sys/class/drm").ok()?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("card") && !name.contains('-') {
            let p = entry.path().join("device/power_dpm_force_performance_level");
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

pub fn get_gpu_dpm() -> Option<String> {
    let path = find_amdgpu_dpm_path()?;
    read_trim(&path)
}

pub fn set_gpu_dpm(level: &str) -> Result<(), String> {
    let norm = match level.trim().to_ascii_lowercase().as_str() {
        "auto" => "auto",
        "low" => "low",
        "high" => "high",
        other => return Err(format!("Unsupported GPU DPM level '{other}' (use auto|low|high)")),
    };
    let path = find_amdgpu_dpm_path()
        .ok_or_else(|| "AMD GPU power_dpm_force_performance_level not found".to_string())?;
    write_sysfs(&path, norm)
}

fn find_battery_dir() -> Option<PathBuf> {
    let rd = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("BAT") {
            return Some(entry.path());
        }
    }
    None
}

pub fn get_ac_online() -> Option<bool> {
    let rd = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in rd.flatten() {
        let p = entry.path();
        if read_trim(&p.join("type")).as_deref() == Some("Mains") {
            return read_i32(&p.join("online")).map(|v| v != 0);
        }
    }
    None
}

pub fn get_battery_info() -> (Option<u8>, String, Option<u8>, Option<u8>) {
    let Some(dir) = find_battery_dir() else {
        return (None, String::new(), None, None);
    };
    let cap = read_i32(&dir.join("capacity")).map(|v| v.clamp(0, 100) as u8);
    let status = read_trim(&dir.join("status")).unwrap_or_default();
    let limit = read_i32(&dir.join("charge_control_end_threshold")).map(|v| v.clamp(0, 100) as u8);

    let full = read_f64(&dir.join("charge_full")).or_else(|| read_f64(&dir.join("energy_full")));
    let design = read_f64(&dir.join("charge_full_design"))
        .or_else(|| read_f64(&dir.join("energy_full_design")));
    let health = match (full, design) {
        (Some(f), Some(d)) if d > 0.0 => Some(((f / d) * 100.0).round().clamp(0.0, 100.0) as u8),
        _ => None,
    };

    (cap, status, limit, health)
}

pub fn set_charge_limit(limit: u8) -> Result<(), String> {
    let clamped = limit.clamp(50, 100);
    let dir = find_battery_dir().ok_or_else(|| "Battery sysfs not found".to_string())?;
    let path = dir.join("charge_control_end_threshold");
    if !path.exists() {
        return Err("charge_control_end_threshold not supported on this HP model".to_string());
    }
    write_sysfs(&path, &clamped.to_string())
}

fn find_kbd_led_dir() -> Option<PathBuf> {
    let rd = fs::read_dir("/sys/class/leds").ok()?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.contains("kbd_backlight") {
            return Some(entry.path());
        }
    }
    None
}

pub fn get_kbd_brightness() -> (Option<u8>, u8) {
    let Some(dir) = find_kbd_led_dir() else {
        return (None, 0);
    };
    let cur = read_i32(&dir.join("brightness")).map(|v| v.clamp(0, 255) as u8);
    let max = read_i32(&dir.join("max_brightness"))
        .unwrap_or(1)
        .clamp(1, 255) as u8;
    (cur, max)
}

pub fn set_kbd_brightness(level: u8) -> Result<(), String> {
    let dir = find_kbd_led_dir()
        .ok_or_else(|| "Keyboard backlight sysfs not exposed on this HP model".to_string())?;
    let max = read_i32(&dir.join("max_brightness"))
        .unwrap_or(1)
        .clamp(1, 255) as u8;
    let clamped = level.min(max);
    write_sysfs(&dir.join("brightness"), &clamped.to_string())
}

pub fn read_cpu_temp() -> Option<i32> {
    for name in ["k10temp", "zenpower", "coretemp", "acpitz"] {
        if let Some(dir) = find_hwmon_by_name(name) {
            if let Some(mc) = read_i32(&dir.join("temp1_input")) {
                return Some(mc / 1000);
            }
        }
    }
    None
}

pub fn read_gpu_temp() -> Option<i32> {
    if let Some(dir) = find_hwmon_by_name("amdgpu") {
        if let Some(mc) = read_i32(&dir.join("temp1_input")) {
            return Some(mc / 1000);
        }
    }
    let out = Command::new("nvidia-smi")
        .args(["--query-gpu=temperature.gpu", "--format=csv,noheader,nounits"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    s.lines().next()?.trim().parse::<f32>().ok().map(|v| v.round() as i32)
}

pub fn read_nvme_temp() -> Option<i32> {
    let dir = find_hwmon_by_name("nvme")?;
    let mc = read_i32(&dir.join("temp1_input"))?;
    Some(mc / 1000)
}

pub fn get_tablet_mode() -> Option<bool> {
    let v = read_i32(Path::new("/sys/devices/platform/hp-wmi/tablet"))?;
    Some(v != 0)
}

fn find_accel_dir() -> Option<PathBuf> {
    let rd = fs::read_dir("/sys/bus/iio/devices").ok()?;
    for entry in rd.flatten() {
        let p = entry.path();
        if read_trim(&p.join("name")).as_deref() == Some("accel_3d") {
            return Some(p);
        }
    }
    None
}

pub fn has_accelerometer() -> bool {
    find_accel_dir().is_some()
}

/// Read the 3-axis accelerometer and infer Hyprland screen transform (0=0°, 1=90°, 2=180°, 3=270°).
/// Returns `None` when the laptop is lying flat or below the tilt threshold.
pub fn detect_accel_transform() -> Option<u8> {
    let dir = find_accel_dir()?;
    let scale = read_f64(&dir.join("in_accel_scale")).unwrap_or(1.0);
    let x = read_f64(&dir.join("in_accel_x_raw"))? * scale;
    let y = read_f64(&dir.join("in_accel_y_raw"))? * scale;
    let z = read_f64(&dir.join("in_accel_z_raw"))? * scale;

    let mag = (x * x + y * y + z * z).sqrt();
    if mag < 1e-3 {
        return None;
    }
    let nx = x / mag;
    let ny = y / mag;

    // Require clear tilt (~45° from flat) to avoid accidental flips
    let thresh = 0.65;
    if ny.abs() > nx.abs() && ny.abs() > thresh {
        if ny < 0.0 {
            Some(0) // Normal landscape
        } else {
            Some(2) // Inverted landscape (180°)
        }
    } else if nx.abs() > ny.abs() && nx.abs() > thresh {
        if nx < 0.0 {
            Some(1) // 90°
        } else {
            Some(3) // 270°
        }
    } else {
        None
    }
}

pub fn read_hardware_snapshot(screen_transform: u8) -> HardwareSnapshot {
    let (platform_profile, platform_choices) = get_platform_profile();
    let (fan_max_available, fan_max, cpu_fan_rpm, gpu_fan_rpm) = get_fan_info();
    let cpu_boost = get_cpu_boost();
    let (cpu_governor, cpu_governors) = get_cpu_governor();
    let gpu_dpm = get_gpu_dpm();
    let (battery_pct, battery_status, charge_limit, battery_health_pct) = get_battery_info();
    let ac_online = get_ac_online();
    let (kbd_brightness, kbd_max_brightness) = get_kbd_brightness();
    let cpu_temp_c = read_cpu_temp();
    let gpu_temp_c = read_gpu_temp();
    let nvme_temp_c = read_nvme_temp();
    let tablet_mode = get_tablet_mode();
    let accel_available = has_accelerometer();

    HardwareSnapshot {
        product_name: product_name(),
        platform_profile,
        platform_choices,
        fan_max_available,
        fan_max,
        cpu_fan_rpm,
        gpu_fan_rpm,
        cpu_boost,
        cpu_governor,
        cpu_governors,
        gpu_dpm,
        battery_pct,
        battery_status,
        battery_health_pct,
        ac_online,
        charge_limit,
        kbd_brightness,
        kbd_max_brightness,
        cpu_temp_c,
        gpu_temp_c,
        nvme_temp_c,
        tablet_mode,
        accel_available,
        screen_transform,
    }
}
