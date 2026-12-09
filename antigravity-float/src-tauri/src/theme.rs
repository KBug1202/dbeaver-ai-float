//! Theme sync: 3 layers — (1) bridge-provided palette, (2) auto-detected host app + system
//! dark/light, (3) user `ThemeConfig` preset + overrides.
use crate::state::{ThemeConfig, ThemePalette};
use serde_json::Value;
use std::process::{Command, Stdio};

pub const PRESETS: &[&str] = &[
    "auto",
    "dbeaver-dark",
    "dbeaver-light",
    "datagrip",
    "vscode",
    "pgadmin",
    "neutral-dark",
    "neutral-light",
];

fn pal(
    source: &str,
    is_dark: bool,
    c: [&str; 8],
    radius_px: u32,
) -> ThemePalette {
    ThemePalette {
        source: source.to_string(),
        is_dark,
        bg: c[0].to_string(),
        surface: c[1].to_string(),
        border: c[2].to_string(),
        border_focus: c[3].to_string(),
        text: c[4].to_string(),
        muted: c[5].to_string(),
        accent: c[6].to_string(),
        ok: c[7].to_string(),
        radius_px,
    }
}

pub fn dbeaver_dark() -> ThemePalette {
    pal("dbeaver-dark", true, ["#2f2f2f", "#242424", "#4a4a4a", "#739eca", "#e6e6e6", "#9a9a9a", "#739eca", "#8bc34a"], 6)
}
pub fn dbeaver_light() -> ThemePalette {
    pal("dbeaver-light", false, ["#f5f5f5", "#ffffff", "#c8c8c8", "#4a7bb0", "#222222", "#707070", "#3b6ea5", "#2e7d32"], 6)
}
pub fn datagrip() -> ThemePalette {
    pal("datagrip", true, ["#2b2d30", "#1e1f22", "#43454a", "#3574f0", "#dfe1e5", "#868a91", "#548af7", "#5fb865"], 8)
}
pub fn vscode() -> ThemePalette {
    pal("vscode", true, ["#1e1e1e", "#252526", "#3c3c3c", "#007fd4", "#cccccc", "#858585", "#3794ff", "#89d185"], 4)
}
pub fn pgadmin() -> ThemePalette {
    pal("pgadmin", false, ["#ebeef3", "#ffffff", "#dde0e6", "#326690", "#222222", "#6b7280", "#326690", "#2e7d32"], 4)
}
pub fn neutral_dark() -> ThemePalette {
    pal("neutral-dark", true, ["#1f1f1f", "#181818", "#3a3a3a", "#8a8a8a", "#e8e8e8", "#8f8f8f", "#9ab8e0", "#8bc34a"], 6)
}
pub fn neutral_light() -> ThemePalette {
    pal("neutral-light", false, ["#f4f4f4", "#ffffff", "#d0d0d0", "#8a8a8a", "#1f1f1f", "#707070", "#3b6ea5", "#2e7d32"], 6)
}

/// Host app kinds recognised from a window class/title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostApp {
    DBeaver,
    DataGrip,
    VsCode,
    PgAdmin,
    Terminal,
}

pub fn classify_window(class: &str, title: &str) -> Option<HostApp> {
    let c = class.to_lowercase();
    let t = title.to_lowercase();
    let has = |k: &str| c.contains(k) || t.contains(k);
    if has("dbeaver") {
        Some(HostApp::DBeaver)
    } else if has("datagrip") || has("jetbrains") {
        Some(HostApp::DataGrip)
    } else if c == "code"
        || c.starts_with("code-")
        || c.contains("vscode")
        || t.contains("visual studio code")
        || has("cursor")
    {
        Some(HostApp::VsCode)
    } else if has("pgadmin")
        || has("beekeeper")
        || has("tableplus")
        || has("workbench")
        || has("heidisql")
        || has("ssms")
        || has("sql server management")
    {
        Some(HostApp::PgAdmin)
    } else if c.contains("terminal")
        || c.contains("kitty")
        || c.contains("alacritty")
        || c == "foot"
        || c.contains("wezterm")
        || c.contains("konsole")
    {
        Some(HostApp::Terminal)
    } else {
        None
    }
}

fn is_own_window(class: &str, title: &str) -> bool {
    let c = class.to_lowercase();
    c.contains("antigravity-float")
        || c.contains("com.local.antigravity.float")
        || title.starts_with("agy-indicator")
        || title == "Antigravity Float"
}

/// Pick the active (or previous, skipping our own windows) host app.
#[cfg(target_os = "linux")]
fn detect_host_app() -> Option<HostApp> {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let run = |arg: &str| -> Option<Value> {
        let out = Command::new("hyprctl")
            .args([arg, "-j"])
            .stdin(Stdio::null())
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        serde_json::from_slice(&out.stdout).ok()
    };
    let s = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();

    if let Some(Value::Array(clients)) = run("clients") {
        let mut ranked: Vec<(i64, HostApp)> = clients
            .iter()
            .filter(|c| {
                c.get("mapped").and_then(|v| v.as_bool()).unwrap_or(true)
                    && !c.get("hidden").and_then(|v| v.as_bool()).unwrap_or(false)
            })
            .filter(|c| !is_own_window(&s(c, "class"), &s(c, "title")))
            .filter_map(|c| {
                let id = c.get("focusHistoryID").and_then(|v| v.as_i64()).unwrap_or(i64::MAX);
                classify_window(&s(c, "class"), &s(c, "title")).map(|a| (id, a))
            })
            .collect();
        ranked.sort_by_key(|x| x.0);
        // Only trust the most recently focused non-own window.
        let top_any = clients
            .iter()
            .filter(|c| !is_own_window(&s(c, "class"), &s(c, "title")))
            .filter(|c| c.get("mapped").and_then(|v| v.as_bool()).unwrap_or(true))
            .min_by_key(|c| c.get("focusHistoryID").and_then(|v| v.as_i64()).unwrap_or(i64::MAX));
        if let Some(t) = top_any {
            return classify_window(&s(t, "class"), &s(t, "title"));
        }
        return ranked.first().map(|x| x.1);
    }
    let v = run("activewindow")?;
    if is_own_window(&s(&v, "class"), &s(&v, "title")) {
        return None;
    }
    classify_window(&s(&v, "class"), &s(&v, "title"))
}

#[cfg(not(target_os = "linux"))]
fn detect_host_app() -> Option<HostApp> {
    None
}

pub fn system_is_dark() -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "color-scheme"])
            .stdin(Stdio::null())
            .output()
        {
            let t = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if t.contains("prefer-light") {
                return false;
            }
            if t.contains("dark") {
                return true;
            }
        }
        if let Ok(out) = Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
            .stdin(Stdio::null())
            .output()
        {
            let t = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if !t.trim().is_empty() {
                return !t.contains("light") || t.contains("dark");
            }
        }
        true
    }
    #[cfg(windows)]
    {
        if let Ok(out) = Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                "/v",
                "AppsUseLightTheme",
            ])
            .stdin(Stdio::null())
            .output()
        {
            let t = String::from_utf8_lossy(&out.stdout);
            return !t.contains("0x1");
        }
        true
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        true
    }
}

pub fn preset_by_name(name: &str) -> Option<ThemePalette> {
    Some(match name {
        "dbeaver-dark" => dbeaver_dark(),
        "dbeaver-light" => dbeaver_light(),
        "datagrip" => datagrip(),
        "vscode" => vscode(),
        "pgadmin" => pgadmin(),
        "neutral-dark" => neutral_dark(),
        "neutral-light" => neutral_light(),
        _ => return None,
    })
}

/// Layer 2: built-in preset for detected app + system scheme.
pub fn auto_palette(app: Option<HostApp>, sys_dark: bool) -> ThemePalette {
    match app {
        Some(HostApp::DBeaver) => {
            if sys_dark { dbeaver_dark() } else { dbeaver_light() }
        }
        Some(HostApp::DataGrip) => datagrip(),
        Some(HostApp::VsCode) => vscode(),
        Some(HostApp::PgAdmin) => pgadmin(),
        Some(HostApp::Terminal) | None => {
            if app.is_none() && sys_dark {
                dbeaver_dark()
            } else if sys_dark {
                neutral_dark()
            } else {
                neutral_light()
            }
        }
    }
}

pub fn is_hex_color(s: &str) -> bool {
    let b = s.strip_prefix('#').unwrap_or("");
    (b.len() == 3 || b.len() == 6) && b.chars().all(|c| c.is_ascii_hexdigit())
}

/// Layer 3: user preset + overrides on top of a base (auto) palette.
pub fn apply_config(base: ThemePalette, cfg: &ThemeConfig) -> ThemePalette {
    let mut p = preset_by_name(&cfg.preset).unwrap_or(base);
    if let Some(bg) = cfg.bg_override.as_deref().filter(|c| is_hex_color(c)) {
        p.bg = bg.to_string();
        p.source = format!("{}+custom", p.source);
    }
    if let Some(b) = cfg.border_override.as_deref().filter(|c| is_hex_color(c)) {
        p.border = b.to_string();
    }
    if let Some(r) = cfg.radius_override {
        p.radius_px = r.min(24);
    }
    p
}

/// Resolve the final palette. `bridge` is Layer 1 (from the DBeaver plugin).
pub fn resolve(bridge: Option<&ThemePalette>, cfg: &ThemeConfig) -> ThemePalette {
    let base = if cfg.preset == "auto" {
        match bridge {
            Some(b) => b.clone(),
            None => auto_palette(detect_host_app(), system_is_dark()),
        }
    } else {
        dbeaver_dark()
    };
    apply_config(base, cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_dbeaver_dark() {
        let p = auto_palette(None, true);
        assert_eq!((p.bg.as_str(), p.surface.as_str(), p.border.as_str()), ("#2f2f2f", "#242424", "#4a4a4a"));
        assert_eq!(p.accent, "#739eca");
        assert_eq!(p.radius_px, 6);
        assert!(p.is_dark);
    }

    #[test]
    fn classify() {
        assert_eq!(classify_window("DBeaver", ""), Some(HostApp::DBeaver));
        assert_eq!(classify_window("jetbrains-datagrip", ""), Some(HostApp::DataGrip));
        assert_eq!(classify_window("Code", ""), Some(HostApp::VsCode));
        assert_eq!(classify_window("Cursor", ""), Some(HostApp::VsCode));
        assert_eq!(classify_window("pgadmin4", ""), Some(HostApp::PgAdmin));
        assert_eq!(classify_window("kitty", ""), Some(HostApp::Terminal));
        assert_eq!(classify_window("firefox", "x"), None);
    }

    #[test]
    fn light_system_dbeaver() {
        assert!(!auto_palette(Some(HostApp::DBeaver), false).is_dark);
        assert!(!auto_palette(Some(HostApp::Terminal), false).is_dark);
    }

    #[test]
    fn preset_and_overrides() {
        let cfg = ThemeConfig {
            preset: "vscode".into(),
            bg_override: Some("#101010".into()),
            border_override: Some("bad".into()),
            radius_override: Some(99),
        };
        let p = apply_config(dbeaver_dark(), &cfg);
        assert_eq!(p.bg, "#101010");
        assert_eq!(p.border, "#3c3c3c");
        assert_eq!(p.radius_px, 24);
        assert!(p.source.starts_with("vscode"));
    }

    #[test]
    fn auto_keeps_base() {
        let p = apply_config(datagrip(), &ThemeConfig::default());
        assert_eq!(p.source, "datagrip");
    }

    #[test]
    fn hex_validation() {
        assert!(is_hex_color("#abc") && is_hex_color("#A1B2C3"));
        assert!(!is_hex_color("abc") && !is_hex_color("#abcd") && !is_hex_color("#ggg"));
    }
}
