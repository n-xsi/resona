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

/// A font from the Windows fonts folder, mapped rather than read: only the parts actually drawn
/// are ever loaded, and they don't count against Resona's own memory. The CJK fallbacks alone
/// are 45 MB of files, almost none of which a typical library touches.
fn load(defs: &mut FontDefinitions, key: &str, file: &str) -> bool {
    let path = format!("C:\\Windows\\Fonts\\{file}");
    let Ok(f) = std::fs::File::open(&path) else { return false };
    // Safety: system fonts aren't modified while in use (Windows locks them).
    let Ok(map) = (unsafe { memmap2::Mmap::map(&f) }) else { return false };
    // Fonts live as long as the app, so the mapping is never unmapped.
    let bytes: &'static [u8] = Box::leak(Box::new(map));
    defs.font_data.insert(key.to_owned(), Arc::new(FontData::from_static(bytes)));
    true
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();

    // Text: Segoe UI Variable, with Segoe UI as fallback. Semibold and bold faces as their own families.
    let mut text = Vec::new();
    for (k, f) in [("segvar", "SegUIVar.ttf"), ("segoe", "segoeui.ttf")] {
        if load(&mut defs, k, f) {
            text.push(k.to_owned());
        }
    }
    // Wider script coverage for track titles in other languages.
    let mut fallback = Vec::new();
    for (k, f) in
        [("sym", "seguisym.ttf"), ("jp", "YuGothM.ttc"), ("kr", "malgun.ttf"), ("zh", "msyh.ttc"), ("ar", "arial.ttf")]
    {
        if load(&mut defs, k, f) {
            fallback.push(k.to_owned());
        }
    }
    let semi_ok = load(&mut defs, "segsemi", "seguisb.ttf");
    let bold_ok = load(&mut defs, "segbold", "segoeuib.ttf");
    let icons_ok = load(&mut defs, "fluent", "SegoeIcons.ttf") || load(&mut defs, "fluent", "segmdl2.ttf");

    let prop = defs.families.entry(FontFamily::Proportional).or_default();
    for (i, k) in text.iter().enumerate() {
        prop.insert(i, k.clone());
    }
    prop.extend(fallback.iter().cloned());
    let prop_list = prop.clone();

    let with_head = |head: Option<&str>| {
        let mut v: Vec<String> = head.map(|h| vec![h.to_owned()]).unwrap_or_default();
        v.extend(prop_list.iter().cloned());
        v
    };
    let semi_list = with_head(semi_ok.then_some("segsemi"));
    let bold_list = with_head(bold_ok.then_some("segbold"));
    let icon_list = with_head(icons_ok.then_some("fluent"));
    defs.families.insert(semibold(), semi_list);
    defs.families.insert(bold(), bold_list);
    defs.families.insert(icons(), icon_list);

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
