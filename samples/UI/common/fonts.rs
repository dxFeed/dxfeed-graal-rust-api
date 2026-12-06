//! The font of the window samples. They embed no font, as the default fonts of egui are under licences the samples
//! keep out (see `samples/Cargo.toml`): the first system font found among a few common ones serves all the text.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{FontData, FontDefinitions, FontFamily};

/// The fonts tried, in order: Windows, macOS, then the common places of DejaVu, Liberation and Noto on Linux.
fn candidates() -> Vec<PathBuf> {
    let windows = std::env::var_os("WINDIR").map_or_else(|| PathBuf::from("C:\\Windows"), PathBuf::from);
    let mut paths = vec![
        windows.join("Fonts").join("segoeui.ttf"),
        windows.join("Fonts").join("arial.ttf"),
    ];
    paths.extend(
        [
            "/System/Library/Fonts/Helvetica.ttc",
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        ]
        .map(PathBuf::from),
    );
    paths
}

/// The fonts of the window: the first system font found, for both the proportional and the monospace text; an error
/// naming the paths tried if there is none.
pub fn system_fonts() -> Result<FontDefinitions, String> {
    let paths = candidates();
    let Some(bytes) = paths.iter().find_map(|path| std::fs::read(path).ok()) else {
        let tried: Vec<_> = paths.iter().map(|path| path.display().to_string()).collect();
        return Err(format!("No font found; tried:\n  {}", tried.join("\n  ")));
    };
    let mut fonts = FontDefinitions::empty();
    fonts
        .font_data
        .insert("system".to_owned(), Arc::new(FontData::from_owned(bytes)));
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, vec!["system".to_owned()]);
    }
    Ok(fonts)
}
