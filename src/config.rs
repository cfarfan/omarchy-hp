//! Zero-dependency TOML config loader/saver for ~/.config/omarchy-hp/config.toml.

use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Default)]
pub struct ProfileSettings {
    pub platform_profile: Option<String>,
    pub fan_max: Option<bool>,
    pub cpu_boost: Option<bool>,
    pub cpu_governor: Option<String>,
    pub gpu_dpm: Option<String>,
    pub charge_limit: Option<u8>,
    pub kbd_brightness: Option<u8>,
    pub auto_rotate: Option<bool>,
    pub temp_unit: Option<String>,
}

impl ProfileSettings {
    pub fn merged_with(&self, overlay: &ProfileSettings) -> ProfileSettings {
        ProfileSettings {
            platform_profile: overlay
                .platform_profile
                .clone()
                .or_else(|| self.platform_profile.clone()),
            fan_max: overlay.fan_max.or(self.fan_max),
            cpu_boost: overlay.cpu_boost.or(self.cpu_boost),
            cpu_governor: overlay
                .cpu_governor
                .clone()
                .or_else(|| self.cpu_governor.clone()),
            gpu_dpm: overlay.gpu_dpm.clone().or_else(|| self.gpu_dpm.clone()),
            charge_limit: overlay.charge_limit.or(self.charge_limit),
            kbd_brightness: overlay.kbd_brightness.or(self.kbd_brightness),
            auto_rotate: overlay.auto_rotate.or(self.auto_rotate),
            temp_unit: overlay.temp_unit.clone().or_else(|| self.temp_unit.clone()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppProfile {
    pub name: String,
    pub class_pattern: String,
    pub settings: ProfileSettings,
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub default: ProfileSettings,
    pub profiles: Vec<AppProfile>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            default: ProfileSettings {
                platform_profile: Some("balanced".into()),
                fan_max: Some(false),
                cpu_boost: Some(true),
                cpu_governor: Some("schedutil".into()),
                gpu_dpm: Some("auto".into()),
                auto_rotate: Some(false),
                ..Default::default()
            },
            profiles: vec![
                AppProfile {
                    name: "Performance".into(),
                    class_pattern: "(?i)(steam_app_|gamescope|blender|obs|resolve)".into(),
                    settings: ProfileSettings {
                        platform_profile: Some("performance".into()),
                        cpu_boost: Some(true),
                        cpu_governor: Some("performance".into()),
                        gpu_dpm: Some("high".into()),
                        ..Default::default()
                    },
                },
                AppProfile {
                    name: "Quiet".into(),
                    class_pattern: "(?i)(mpv|vlc|zathura|evince)".into(),
                    settings: ProfileSettings {
                        platform_profile: Some("quiet".into()),
                        fan_max: Some(false),
                        cpu_boost: Some(false),
                        gpu_dpm: Some("low".into()),
                        ..Default::default()
                    },
                },
            ],
        }
    }
}

pub fn config_path() -> PathBuf {
    let base = env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(env::var("HOME").unwrap_or_else(|_| ".".into())).join(".config")
        });
    base.join("omarchy-hp").join("config.toml")
}

impl AppConfig {
    pub fn load_or_create() -> Self {
        let path = config_path();
        if let Ok(text) = fs::read_to_string(&path) {
            return Self::parse(&text);
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir config dir: {e}"))?;
        }
        let content = self.to_toml();
        fs::write(&path, content).map_err(|e| format!("write {}: {e}", path.display()))
    }

    pub fn profile_names(&self) -> Vec<String> {
        let mut names = vec!["default".to_string()];
        for p in &self.profiles {
            names.push(p.name.clone());
        }
        names
    }

    pub fn settings_mut(&mut self, name: &str) -> Option<&mut ProfileSettings> {
        if name == "default" {
            Some(&mut self.default)
        } else {
            self.profiles
                .iter_mut()
                .find(|p| p.name.eq_ignore_ascii_case(name))
                .map(|p| &mut p.settings)
        }
    }

    pub fn effective_settings(&self, name: &str) -> ProfileSettings {
        if name == "default" {
            return self.default.clone();
        }
        if let Some(p) = self
            .profiles
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
        {
            self.default.merged_with(&p.settings)
        } else {
            self.default.clone()
        }
    }

    pub fn match_window_class(&self, class: &str) -> Option<&AppProfile> {
        if class.is_empty() {
            return None;
        }
        self.profiles
            .iter()
            .find(|p| !p.class_pattern.is_empty() && pattern_matches(&p.class_pattern, class))
    }

    fn parse(text: &str) -> Self {
        let mut cfg = AppConfig {
            default: ProfileSettings::default(),
            profiles: Vec::new(),
        };

        enum Section {
            None,
            Default,
            Profile(usize),
        }
        let mut sec = Section::None;

        for raw_line in text.lines() {
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line == "[default]" {
                sec = Section::Default;
                continue;
            }
            if line == "[[profile]]" {
                cfg.profiles.push(AppProfile {
                    name: format!("Profile{}", cfg.profiles.len() + 1),
                    class_pattern: String::new(),
                    settings: ProfileSettings::default(),
                });
                sec = Section::Profile(cfg.profiles.len() - 1);
                continue;
            }
            if line.starts_with('[') {
                sec = Section::None;
                continue;
            }

            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let key = k.trim();
            let val = unquote(v.trim());

            match sec {
                Section::Default => apply_kv(&mut cfg.default, key, &val),
                Section::Profile(idx) => {
                    if let Some(p) = cfg.profiles.get_mut(idx) {
                        match key {
                            "name" => p.name = val,
                            "class" => p.class_pattern = val,
                            _ => apply_kv(&mut p.settings, key, &val),
                        }
                    }
                }
                Section::None => {}
            }
        }
        cfg
    }

    fn to_toml(&self) -> String {
        let mut out = String::new();
        out.push_str("# omarchy-hp configuration\n\n[default]\n");
        write_settings_toml(&mut out, &self.default);
        for p in &self.profiles {
            out.push_str("\n[[profile]]\n");
            out.push_str(&format!("name = {}\n", quote(&p.name)));
            out.push_str(&format!("class = {}\n", quote(&p.class_pattern)));
            write_settings_toml(&mut out, &p.settings);
        }
        out
    }
}

fn apply_kv(s: &mut ProfileSettings, key: &str, val: &str) {
    match key {
        "platform_profile" => s.platform_profile = Some(val.to_string()),
        "fan_max" => s.fan_max = parse_bool(val),
        "cpu_boost" => s.cpu_boost = parse_bool(val),
        "cpu_governor" => s.cpu_governor = Some(val.to_string()),
        "gpu_dpm" => s.gpu_dpm = Some(val.to_string()),
        "charge_limit" => s.charge_limit = val.parse().ok(),
        "kbd_brightness" => s.kbd_brightness = val.parse().ok(),
        "auto_rotate" => s.auto_rotate = parse_bool(val),
        "temp_unit" => s.temp_unit = Some(val.to_ascii_lowercase()),
        _ => {}
    }
}

fn write_settings_toml(out: &mut String, s: &ProfileSettings) {
    if let Some(v) = &s.platform_profile {
        out.push_str(&format!("platform_profile = {}\n", quote(v)));
    }
    if let Some(v) = s.fan_max {
        out.push_str(&format!("fan_max = {v}\n"));
    }
    if let Some(v) = s.cpu_boost {
        out.push_str(&format!("cpu_boost = {v}\n"));
    }
    if let Some(v) = &s.cpu_governor {
        out.push_str(&format!("cpu_governor = {}\n", quote(v)));
    }
    if let Some(v) = &s.gpu_dpm {
        out.push_str(&format!("gpu_dpm = {}\n", quote(v)));
    }
    if let Some(v) = s.charge_limit {
        out.push_str(&format!("charge_limit = {v}\n"));
    }
    if let Some(v) = s.kbd_brightness {
        out.push_str(&format!("kbd_brightness = {v}\n"));
    }
    if let Some(v) = s.auto_rotate {
        out.push_str(&format!("auto_rotate = {v}\n"));
    }
    if let Some(v) = &s.temp_unit {
        out.push_str(&format!("temp_unit = {}\n", quote(v)));
    }
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..i],
            _ => {}
        }
    }
    line
}

fn unquote(s: &str) -> String {
    if let Some(inner) = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        inner.replace("\\\"", "\"").replace("\\\\", "\\")
    } else {
        s.to_string()
    }
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Lightweight pattern matcher supporting `(?i)`, `^`, `$`, `(...)`, and `|` alternation.
fn pattern_matches(pattern: &str, text: &str) -> bool {
    let (case_insensitive, pat) = if let Some(rest) = pattern.strip_prefix("(?i)") {
        (true, rest)
    } else {
        (false, pattern)
    };
    let pat = pat
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(pat);

    let hay = if case_insensitive {
        text.to_ascii_lowercase()
    } else {
        text.to_string()
    };

    for alt in pat.split('|') {
        let mut token = alt.trim();
        let anchored_start = token.starts_with('^');
        if anchored_start {
            token = &token[1..];
        }
        let anchored_end = token.ends_with('$');
        if anchored_end {
            token = &token[..token.len() - 1];
        }
        if token.is_empty() {
            continue;
        }
        let needle = if case_insensitive {
            token.to_ascii_lowercase()
        } else {
            token.to_string()
        };
        let matched = match (anchored_start, anchored_end) {
            (true, true) => hay == needle,
            (true, false) => hay.starts_with(&needle),
            (false, true) => hay.ends_with(&needle),
            (false, false) => hay.contains(&needle),
        };
        if matched {
            return true;
        }
    }
    false
}
