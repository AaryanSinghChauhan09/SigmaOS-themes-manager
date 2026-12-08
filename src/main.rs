#![forbid(unsafe_code)]
use sigmaos_themes_manager::*;

fn main() {
    let themes = scan_all();
    let gtk = themes.iter().filter(|t| t.kind == ThemeKind::Gtk).count();
    let icons = themes.iter().filter(|t| t.kind == ThemeKind::Icon).count();
    let cursors = themes
        .iter()
        .filter(|t| t.kind == ThemeKind::Cursor)
        .count();
    println!(
        "themes: gtk={gtk} icons={icons} cursors={cursors} total={}",
        themes.len()
    );
    if let Some(c) = current_gtk_theme() {
        println!("current gtk-theme: {c}");
    }
    for f in findings(&themes, current_gtk_theme().as_deref()) {
        println!("finding: {f}");
    }
    for t in themes.iter().take(15) {
        println!(
            "  {:?} {} gtk={:?} complete={}",
            t.kind, t.name, t.gtk_versions, t.complete
        );
    }
}
