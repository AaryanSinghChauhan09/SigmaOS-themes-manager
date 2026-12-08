#![forbid(unsafe_code)]
//! SigmaOS-themes-manager — GTK/icon/cursor theme inventory.
//!
//! Scans theme directories (/usr/share/themes, ~/.themes,
//! /usr/share/icons, ~/.icons, /usr/share/icons/*/cursors),
//! detects current theme via gsettings/xrdb, and validates
//! theme completeness (gtk-2.0/3.0/4.0 dirs, index.theme).

use std::path::{Path, PathBuf};

/// A discovered theme.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: String,
    pub kind: ThemeKind,
    pub path: PathBuf,
    pub gtk_versions: Vec<u32>, // 2,3,4 present
    pub has_index: bool,
    pub complete: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemeKind {
    Gtk,
    Icon,
    Cursor,
    Other,
}

/// Classify a theme dir by context.
pub fn classify_dir(dir: &Path) -> ThemeKind {
    let s = dir.display().to_string();
    if s.contains("/themes/") || s.ends_with("themes") {
        ThemeKind::Gtk
    } else if s.contains("/icons/") || s.contains("/.icons/") {
        ThemeKind::Icon
    } else if s.contains("cursors") {
        ThemeKind::Cursor
    } else {
        ThemeKind::Other
    }
}

/// Scan one theme root for themes.
pub fn scan_themes(root: &Path, kind: ThemeKind) -> Vec<Theme> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(root) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let mut gtk_versions = Vec::new();
        for v in [2u32, 3, 4] {
            if p.join(format!("gtk-{v}.0")).is_dir() {
                gtk_versions.push(v);
            }
        }
        let has_index = p.join("index.theme").is_file();
        let complete = has_index && !gtk_versions.is_empty();
        out.push(Theme {
            name,
            kind,
            path: p.clone(),
            gtk_versions,
            has_index,
            complete,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Scan all standard theme roots.
pub fn scan_all() -> Vec<Theme> {
    let mut out = Vec::new();
    let roots: &[(&str, ThemeKind)] = &[
        ("/usr/share/themes", ThemeKind::Gtk),
        ("/usr/local/share/themes", ThemeKind::Gtk),
        ("~/.themes", ThemeKind::Gtk),
        ("/usr/share/icons", ThemeKind::Icon),
        ("~/.icons", ThemeKind::Icon),
        ("/usr/share/icons", ThemeKind::Cursor), // cursors subdir handled below
    ];
    for (r, k) in roots {
        let path = if let Some(rest) = r.strip_prefix("~/") {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest)
        } else {
            PathBuf::from(r)
        };
        out.extend(scan_themes(&path, *k));
    }
    // cursor themes live under <icon-theme>/cursors
    for theme_dir in [
        "/usr/share/icons",
        &format!("{}/.icons", std::env::var("HOME").unwrap_or_default()),
    ] {
        let Ok(rd) = std::fs::read_dir(theme_dir) else {
            continue;
        };
        for e in rd.flatten() {
            let cur = e.path().join("cursors");
            if cur.is_dir() {
                out.push(Theme {
                    name: format!("{}/cursors", e.file_name().to_string_lossy()),
                    kind: ThemeKind::Cursor,
                    path: cur,
                    gtk_versions: vec![],
                    has_index: true,
                    complete: true,
                });
            }
        }
    }
    out
}

/// Parse `gsettings get org.gnome.desktop.interface gtk-theme`.
pub fn parse_gsettings_theme(out: &str) -> Option<String> {
    let v = out.trim().trim_matches('\'').trim_matches('"');
    if v.is_empty() || v == "''" {
        None
    } else {
        Some(v.to_string())
    }
}

/// Detect current GTK theme via gsettings (live).
pub fn current_gtk_theme() -> Option<String> {
    let out = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_gsettings_theme(&String::from_utf8_lossy(&out.stdout))
}

/// Check whether `name` exists among scanned themes of a kind.
pub fn has_theme(themes: &[Theme], kind: ThemeKind, name: &str) -> bool {
    themes.iter().any(|t| t.kind == kind && t.name == name)
}

/// Findings: incomplete themes, missing current theme.
pub fn findings(themes: &[Theme], current: Option<&str>) -> Vec<String> {
    let mut f = Vec::new();
    for t in themes
        .iter()
        .filter(|t| !t.complete && t.kind == ThemeKind::Gtk)
    {
        f.push(format!(
            "incomplete GTK theme '{}' (gtk={:?}, index={})",
            t.name, t.gtk_versions, t.has_index
        ));
    }
    if let Some(c) = current {
        if !has_theme(themes, ThemeKind::Gtk, c) {
            f.push(format!("current theme '{c}' not found in scan dirs"));
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn mk_tree(base: &Path, theme: &str, gtk3: bool, index: bool) {
        let t = base.join(theme);
        fs::create_dir_all(&t).unwrap();
        if gtk3 {
            fs::create_dir_all(t.join("gtk-3.0")).unwrap();
        }
        if index {
            fs::write(t.join("index.theme"), "[Theme]\nName=x\n").unwrap();
        }
    }

    #[test]
    fn scan_and_classify() {
        let d = std::env::temp_dir().join(format!("themes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        mk_tree(&d, "Adwaita", true, true);
        mk_tree(&d, "Broken", false, true);
        let v = scan_themes(&d, ThemeKind::Gtk);
        assert_eq!(v.len(), 2);
        assert!(v.iter().find(|t| t.name == "Adwaita").unwrap().complete);
        assert!(!v.iter().find(|t| t.name == "Broken").unwrap().complete);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn gsettings_parse() {
        assert_eq!(parse_gsettings_theme("'Adwaita'\n"), Some("Adwaita".into()));
        assert_eq!(parse_gsettings_theme("''\n"), None);
    }

    #[test]
    fn findings_missing_current() {
        let t = vec![Theme {
            name: "A".into(),
            kind: ThemeKind::Gtk,
            path: PathBuf::from("/x"),
            gtk_versions: vec![3],
            has_index: true,
            complete: true,
        }];
        let f = findings(&t, Some("Nope"));
        assert!(f.iter().any(|s| s.contains("Nope")));
    }
}
