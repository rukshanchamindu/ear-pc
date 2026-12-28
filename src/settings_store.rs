use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppSettings {
    pub auto_connect: bool,
    pub logs_enabled: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_connect: true,
            logs_enabled: false,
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
        let parsed = match val {
            "true" | "1" | "yes" => Some(true),
            "false" | "0" | "no" => Some(false),
            _ => None,
        };
        if let Some(b) = parsed {
            match key {
                "auto_connect" => settings.auto_connect = b,
                "logs_enabled" => settings.logs_enabled = b,
                _ => {}
            }
        }
    }
    settings
}

fn format_ini(settings: &AppSettings) -> String {
    format!(
        "auto_connect={}\nlogs_enabled={}\n",
        settings.auto_connect, settings.logs_enabled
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
        };
        let text = format_ini(&orig);
        assert_eq!(parse(&text), orig);
    }

    #[test]
    fn test_settings_parse_comments_and_invalid_values() {
        let raw = "\n# comment\nauto_connect=maybe\nlogs_enabled=1\nunknown=true\n";
        let parsed = parse(raw);
        assert!(parsed.auto_connect); // falls back to default
        assert!(parsed.logs_enabled);
    }

    #[test]
    fn test_settings_parse_crlf_yes_no_and_empty() {
        assert_eq!(parse(""), AppSettings::default());
        let crlf = "auto_connect=no\r\nlogs_enabled=yes\r\n";
        let parsed = parse(crlf);
        assert!(!parsed.auto_connect);
        assert!(parsed.logs_enabled);
    }
}
