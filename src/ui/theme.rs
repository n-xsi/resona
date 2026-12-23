//! Resona palette and egui style: charcoal surfaces,
//! rounded panels, a periwinkle accent. Flat fills; the only gradients are the fades
//! that blend hero artwork into the background.

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke};
use std::sync::Arc;

pub const BG: Color32 = Color32::from_rgb(0x13, 0x13, 0x17); // main canvas
pub const SIDEBAR: Color32 = Color32::from_rgb(0x18, 0x18, 0x1D);
pub const PANEL: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x24); // cards and panels
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x26, 0x2D); // fields, placeholders
pub const HOVER: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x34);
pub const ACTIVE: Color32 = Color32::from_rgb(0x34, 0x34, 0x3E);
pub const LINE: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x33);
pub const LINE_STRONG: Color32 = Color32::from_rgb(0x3D, 0x3D, 0x48);
pub const TEXT: Color32 = Color32::from_rgb(0xF3, 0xF3, 0xF6);
pub const DIM: Color32 = Color32::from_rgb(0x9B, 0x9B, 0xA8);
pub const DIMMER: Color32 = Color32::from_rgb(0x66, 0x66, 0x72);
pub const ACCENT: Color32 = Color32::from_rgb(0x5F, 0x6C, 0xF6);
pub const ACCENT_HOT: Color32 = Color32::from_rgb(0x75, 0x81, 0xFF);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const DANGER: Color32 = Color32::from_rgb(0xE5, 0x64, 0x6A);
pub const GOOD: Color32 = Color32::from_rgb(0x6F, 0xD3, 0x9A);

pub const R_PANEL: u8 = 10;
/// Width of the player column on the right, including its outer margin.
pub const PLAYER_W: f32 = 344.0;
/// Height of the player as a bar, in narrow windows.
pub const PLAYER_BAR_H: f32 = 76.0;
pub const R_CARD: u8 = 8;
pub const R_ART: u8 = 6;

pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn semi(size: f32) -> FontId {
    FontId::new(size, semibold())
}
pub fn heavy(size: f32) -> FontId {
    FontId::new(size, bold())
}
pub fn icon(size: f32) -> FontId {
    FontId::new(size, icons())
}

/// Segoe Fluent Icons code points.
pub mod ic {
    pub const PLAY: &str = "\u{E768}";
    pub const PREV: &str = "\u{E892}";
    pub const NEXT: &str = "\u{E893}";
    pub const SHUFFLE: &str = "\u{E8B1}";
    pub const REPEAT_ALL: &str = "\u{E8EE}";
    pub const REPEAT_ONE: &str = "\u{E8ED}";
    pub const VOL1: &str = "\u{E993}";
    pub const VOL2: &str = "\u{E994}";
    pub const VOL3: &str = "\u{E995}";
    pub const MUTE: &str = "\u{E74F}";
    pub const HOME: &str = "\u{E80F}";
    pub const SEARCH: &str = "\u{E721}";
    pub const LIBRARY: &str = "\u{E8F1}";
    pub const HEART: &str = "\u{EB51}";
    pub const HEART_FILL: &str = "\u{EB52}";
    pub const BACK: &str = "\u{E72B}";
    pub const FORWARD: &str = "\u{E72A}";
    pub const QUEUE: &str = "\u{E8FD}";
    pub const NOTE: &str = "\u{EC4F}";
    pub const PERSON: &str = "\u{E77B}";
    pub const CLOCK: &str = "\u{E823}";
    pub const SIGN_OUT: &str = "\u{F3B1}";
    pub const CLOSE: &str = "\u{E711}";
    pub const ALBUM: &str = "\u{E93C}";
    pub const LIST: &str = "\u{E8A4}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const ADD: &str = "\u{E710}";
    pub const UP: &str = "\u{E70E}";
    pub const DOWN: &str = "\u{E70D}";
    pub const PC: &str = "\u{E7F4}";
    pub const WIN_MIN: &str = "\u{E921}";
    pub const WIN_MAX: &str = "\u{E922}";
    pub const WIN_RESTORE: &str = "\u{E923}";
    pub const WIN_CLOSE: &str = "\u{E8BB}";
    /// Speech bubble, for lyrics.
    pub const LYRICS: &str = "\u{E8BD}";
    pub const FULLSCREEN: &str = "\u{E740}";
    pub const EXIT_FULLSCREEN: &str = "\u{E73F}";
    pub const PIN: &str = "\u{E718}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const SYNC: &str = "\u{E72C}";
    pub const UNPIN: &str = "\u{E77A}";
    pub const SORT: &str = "\u{E8CB}";
    pub const FILTER: &str = "\u{E71C}";
    pub const CHECK: &str = "\u{E73E}";
    pub const COPY: &str = "\u{E8C8}";
    pub const PANE_CLOSE: &str = "\u{E89F}";
    pub const PANE_OPEN: &str = "\u{E8A0}";
    pub const VIEW_COMPACT: &str = "\u{E8FD}";
    pub const VIEW_COVERS: &str = "\u{E80A}";
}

/// Maps a font file rather than reading it: only the parts actually drawn are ever loaded, and
/// they don't count against Resona's own memory. The CJK fallbacks alone are 45 MB of files,
/// almost none of which a typical library touches.
fn load_file(defs: &mut FontDefinitions, key: &str, path: &std::path::Path, index: u32) -> bool {
    let Ok(f) = std::fs::File::open(path) else { return false };
    // Safety: installed fonts aren't rewritten while in use.
    let Ok(map) = (unsafe { memmap2::Mmap::map(&f) }) else { return false };
    // Fonts live as long as the app, so the mapping is never unmapped.
    let bytes: &'static [u8] = Box::leak(Box::new(map));
    let mut data = FontData::from_static(bytes);
    data.index = index;
    defs.font_data.insert(key.to_owned(), Arc::new(data));
    true
}

/// The faces to use, by key in `FontDefinitions::font_data`.
#[derive(Default)]
struct Faces {
    text: Vec<String>,
    /// Wider script coverage for titles in other languages.
    fallback: Vec<String>,
    /// The same in bold, where it's installed.
    fallback_bold: Vec<String>,
    semibold: Option<String>,
    bold: Option<String>,
    icons: Option<String>,
}

/// Windows: Segoe UI Variable and Segoe Fluent Icons, from the system.
fn windows_faces(defs: &mut FontDefinitions) -> Faces {
    let mut load = |key: &str, file: &str| {
        load_file(defs, key, std::path::Path::new(&format!("C:\\Windows\\Fonts\\{file}")), 0).then(|| key.to_owned())
    };
    let mut f = Faces::default();
    f.text.extend([load("segvar", "SegUIVar.ttf"), load("segoe", "segoeui.ttf")].into_iter().flatten());
    f.fallback.extend(
        [
            load("sym", "seguisym.ttf"),
            load("jp", "YuGothM.ttc"),
            load("kr", "malgun.ttf"),
            load("zh", "msyh.ttc"),
            load("ar", "arial.ttf"),
        ]
        .into_iter()
        .flatten(),
    );
    f.fallback_bold.extend(
        [
            load("jp-bold", "YuGothB.ttc"),
            load("kr-bold", "malgunbd.ttf"),
            load("zh-bold", "msyhbd.ttc"),
            load("ar-bold", "arialbd.ttf"),
        ]
        .into_iter()
        .flatten(),
    );
    f.semibold = load("segsemi", "seguisb.ttf");
    f.bold = load("segbold", "segoeuib.ttf");
    f.icons = load("fluent", "SegoeIcons.ttf").or_else(|| load("fluent", "segmdl2.ttf"));
    f
}

/// Fonts that ship with Resona where the Segoe fonts don't exist (Linux): Inter for text, and
/// Resona's icon font (Phosphor icons at the Segoe code points `ic` uses; see assets/linux).
#[cfg(not(windows))]
fn bundled(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "Inter-Regular.ttf" => include_bytes!("../../assets/linux/Inter-Regular.ttf"),
        "Inter-SemiBold.ttf" => include_bytes!("../../assets/linux/Inter-SemiBold.ttf"),
        "Inter-Bold.ttf" => include_bytes!("../../assets/linux/Inter-Bold.ttf"),
        "resona-icons.ttf" => include_bytes!("../../assets/linux/resona-icons.ttf"),
        _ => return None,
    })
}

/// On Windows the bundled fonts aren't built in; for previewing the Linux look,
/// RESONA_BUNDLED_FONTS can name a folder that has them (assets/linux).
#[cfg(windows)]
fn bundled(name: &str) -> Option<&'static [u8]> {
    let dir = std::env::var_os("RESONA_BUNDLED_FONTS")?;
    let bytes = std::fs::read(std::path::Path::new(&dir).join(name)).ok()?;
    Some(Box::leak(bytes.into_boxed_slice()))
}

/// Where a font that can draw `pattern` is installed, from fontconfig ("file", face index).
fn fontconfig(pattern: &str) -> Option<(std::path::PathBuf, u32)> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{file}|%{index}", pattern]).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?;
    let (file, index) = s.trim().split_once('|')?;
    (!file.is_empty()).then(|| (file.into(), index.parse().unwrap_or(0)))
}

fn portable_faces(defs: &mut FontDefinitions) -> Faces {
    let mut add = |key: &str, file: &str| {
        let bytes = bundled(file)?;
        defs.font_data.insert(key.to_owned(), Arc::new(FontData::from_static(bytes)));
        Some(key.to_owned())
    };
    let mut f = Faces::default();
    f.text.extend(add("inter", "Inter-Regular.ttf"));
    f.semibold = add("inter-semi", "Inter-SemiBold.ttf");
    f.bold = add("inter-bold", "Inter-Bold.ttf");
    f.icons = add("resona-icons", "resona-icons.ttf");
    // Phosphor draws a little smaller in its box than Segoe Fluent does.
    if let Some(d) = defs.font_data.get_mut("resona-icons") {
        Arc::make_mut(d).tweak.scale = 1.12;
    }
    // The installed fonts for other scripts, as fontconfig picks them for each language.
    let mut seen = std::collections::HashSet::new();
    for lang in ["ja", "ko", "zh-cn", "zh-tw", "ar", "he", "th", "hi"] {
        let Some((path, index)) = fontconfig(&format!(":lang={lang}")) else { continue };
        if !seen.insert((path.clone(), index)) {
            continue;
        }
        let key = format!("fc-{lang}");
        if load_file(defs, &key, &path, index) {
            f.fallback.push(key);
        }
    }
    f
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let portable = cfg!(not(windows)) || std::env::var_os("RESONA_BUNDLED_FONTS").is_some();
    let faces = if portable { portable_faces(&mut defs) } else { windows_faces(&mut defs) };

    // Semibold, bold and icons are families of their own, each falling back to the text faces.
    let prop = defs.families.entry(FontFamily::Proportional).or_default();
    for (i, k) in faces.text.iter().enumerate() {
        prop.insert(i, k.clone());
    }
    prop.extend(faces.fallback.iter().cloned());
    let prop_list = prop.clone();

    let with_head = |head: &Option<String>, then: &[String]| {
        let mut v: Vec<String> = head.iter().chain(then).cloned().collect();
        v.extend(prop_list.iter().cloned());
        v
    };
    defs.families.insert(semibold(), with_head(&faces.semibold, &[]));
    defs.families.insert(bold(), with_head(&faces.bold, &faces.fallback_bold));
    defs.families.insert(icons(), with_head(&faces.icons, &[]));

    ctx.set_fonts(defs);
}

pub fn install_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        use egui::TextStyle::*;
        style.text_styles = [
            (Heading, body(22.0)),
            (Body, body(14.0)),
            (Button, body(14.0)),
            (Small, body(12.0)),
            (Monospace, FontId::monospace(13.0)),
        ]
        .into();

        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = Some(TEXT);
        v.panel_fill = BG;
        v.window_corner_radius = CornerRadius::same(R_CARD);
        v.window_fill = RAISED;
        v.window_stroke = Stroke::new(1.0, LINE);
        v.window_corner_radius = CornerRadius::same(R_CARD);
        v.menu_corner_radius = CornerRadius::same(R_CARD);
        v.extreme_bg_color = RAISED;
        v.faint_bg_color = PANEL;
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = ACCENT.linear_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, ACCENT);
        v.slider_trailing_fill = true;
        v.window_shadow = egui::Shadow::NONE;
        v.popup_shadow = egui::Shadow::NONE;

        let w = &mut v.widgets;
        for (wv, fill) in [
            (&mut w.noninteractive, PANEL),
            (&mut w.inactive, RAISED),
            (&mut w.hovered, HOVER),
            (&mut w.active, ACTIVE),
            (&mut w.open, ACTIVE),
        ] {
            wv.bg_fill = fill;
            wv.weak_bg_fill = fill;
            wv.corner_radius = CornerRadius::same(6);
            wv.bg_stroke = Stroke::NONE;
            wv.expansion = 0.0;
        }
        w.noninteractive.fg_stroke = Stroke::new(1.0, DIM);
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        w.inactive.fg_stroke = Stroke::new(1.0, DIM);
        w.hovered.fg_stroke = Stroke::new(1.0, TEXT);
        w.active.fg_stroke = Stroke::new(1.0, TEXT);

        let s = &mut style.spacing;
        s.item_spacing = egui::vec2(8.0, 6.0);
        s.button_padding = egui::vec2(12.0, 6.0);
        s.menu_margin = Margin::same(5);
        // Menus wrap long rows at this width; rows themselves are sized to their text.
        s.menu_width = 280.0;
        s.scroll.bar_width = 8.0;
        s.scroll.floating = true;
    });
}
