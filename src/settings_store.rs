use std::path::PathBuf;

pub const DEFAULT_CASE_LOW_THRESHOLD: u8 = 30;
pub const MIN_CASE_LOW_THRESHOLD: u8 = 10;
pub const MAX_CASE_LOW_THRESHOLD: u8 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppSettings {
    pub auto_connect: bool,
    pub logs_enabled: bool,
    pub case_low_notify: bool,
    pub case_low_threshold: u8,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_connect: true,
            logs_enabled: false,
            case_low_notify: true,
            case_low_threshold: DEFAULT_CASE_LOW_THRESHOLD,
        }
    }
}

pub fn settings_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(|dir| PathBuf::from(dir).join("ear-pc").join("settings.ini"))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME")
            .map(|dir| PathBuf::from(dir).join(".config").join("ear-pc").join("settings.ini"))
    }
}

pub fn load() -> AppSettings {
    let Some(path) = settings_path() else {
        return AppSettings::default();
    };
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(_) => AppSettings::default(),
    }
}

pub fn save(settings: &AppSettings) -> Result<(), String> {
    let path = settings_path().ok_or_else(|| "Could not determine config directory".to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
    }
    std::fs::write(&path, format_ini(settings))
        .map_err(|e| format!("Failed to write {}: {e}", path.display()))
}

fn parse_bool(val: &str) -> Option<bool> {
    match val {
        "true" | "1" | "yes" => Some(true),
        "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

fn parse(text: &str) -> AppSettings {
    let mut settings = AppSettings::default();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "auto_connect" => {
                if let Some(b) = parse_bool(val) {
                    settings.auto_connect = b;
                }
            }
            "logs_enabled" => {
                if let Some(b) = parse_bool(val) {
                    settings.logs_enabled = b;
                }
            }
            "case_low_notify" => {
                if let Some(b) = parse_bool(val) {
                    settings.case_low_notify = b;
                }
            }
            "case_low_threshold" => {
                if let Ok(n) = val.parse::<u8>() {
                    settings.case_low_threshold =
                        n.clamp(MIN_CASE_LOW_THRESHOLD, MAX_CASE_LOW_THRESHOLD);
                }
            }
            _ => {}
        }
    }
    settings
}

fn format_ini(settings: &AppSettings) -> String {
    format!(
        "auto_connect={}\nlogs_enabled={}\ncase_low_notify={}\ncase_low_threshold={}\n",
        settings.auto_connect,
        settings.logs_enabled,
        settings.case_low_notify,
        settings
            .case_low_threshold
            .clamp(MIN_CASE_LOW_THRESHOLD, MAX_CASE_LOW_THRESHOLD),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_settings_round_trip() {
        let orig = AppSettings {
            auto_connect: false,
            logs_enabled: true,
            case_low_notify: false,
            case_low_threshold: 25,
        };
        let text = format_ini(&orig);
        assert_eq!(parse(&text), orig);
    }

    #[test]
    fn test_settings_parse_comments_and_invalid_values() {
        let raw = "\n# comment\nauto_connect=maybe\nlogs_enabled=1\ncase_low_threshold=99\nunknown=true\n";
        let parsed = parse(raw);
        assert!(parsed.auto_connect); // falls back to default
        assert!(parsed.logs_enabled);
        assert!(parsed.case_low_notify); // default on
        assert_eq!(parsed.case_low_threshold, MAX_CASE_LOW_THRESHOLD);
    }

    #[test]
    fn test_settings_parse_crlf_yes_no_and_empty() {
        assert_eq!(parse(""), AppSettings::default());
        let crlf = "auto_connect=no\r\nlogs_enabled=yes\r\ncase_low_notify=0\r\ncase_low_threshold=5\r\n";
        let parsed = parse(crlf);
        assert!(!parsed.auto_connect);
        assert!(parsed.logs_enabled);
        assert!(!parsed.case_low_notify);
        assert_eq!(parsed.case_low_threshold, MIN_CASE_LOW_THRESHOLD);
    }
}
