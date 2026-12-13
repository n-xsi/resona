//! Right-to-left text (Arabic, Persian, Hebrew) in egui.
//!
//! egui shapes each section with HarfBuzz (harfrust), which joins Arabic letters and lays a
//! right-to-left section out reversed, words included. What egui lacks is bidi: a line mixing
//! directions is shaped in one direction (guessed from its first letters). Here each line is
//! split into bidi runs in drawing order, and each run becomes its own section, still in
//! reading order, so HarfBuzz gets one direction per section.

use eframe::egui::{Color32, FontId, text::LayoutJob, text::TextFormat};
use unicode_bidi::{BidiClass, BidiInfo, bidi_class};

fn is_rtl_char(c: char) -> bool {
    matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF)
}

pub fn has_rtl(s: &str) -> bool {
    s.chars().any(is_rtl_char)
}

/// The text reads right to left (its first strong character is RTL).
pub fn is_rtl(s: &str) -> bool {
    for c in s.chars() {
        match bidi_class(c) {
            BidiClass::L => return false,
            BidiClass::R | BidiClass::AL => return true,
            _ => {}
        }
    }
    false
}

/// The pieces of one line, left to right as drawn, each in reading order (for the shaper).
pub fn pieces(s: &str) -> Vec<String> {
    if !has_rtl(s) {
        return vec![s.to_owned()];
    }
    let info = BidiInfo::new(s, None);
    let mut out = Vec::new();
    for para in &info.paragraphs {
        let line = para.range.clone();
        let (levels, runs) = info.visual_runs(para, line);
        for run in runs {
            let text = s[run.clone()].trim_end_matches(['\n', '\r']);
            if text.is_empty() {
                continue;
            }
            let _ = &levels;
            out.push(text.to_owned());
        }
    }
    out
}

/// A layout job drawing `s` (one line) in the right order.
pub fn job(s: &str, font: FontId, color: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    push(&mut job, s, font, color);
    job
}

/// Add one line to `job`, one section per direction run. `LayoutJob::append` merges a section
/// into the previous one when the format matches and there's no leading space, which would
/// shape the runs together again; a vanishingly small leading space keeps them apart.
pub fn push(job: &mut LayoutJob, s: &str, font: FontId, color: Color32) {
    for (i, p) in pieces(s).iter().enumerate() {
        let lead = if i == 0 { 0.0 } else { f32::MIN_POSITIVE };
        job.append(p, lead, TextFormat::simple(font.clone(), color));
    }
}

/// Word-wrap `s` to `max_w` (measured with `width`) in reading order, so the first row holds
/// the start of the sentence. Rows are returned in reading order; lay each out with [`job`].
pub fn rows(s: &str, max_w: f32, max_rows: usize, width: impl Fn(&str) -> f32) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let next = if cur.is_empty() { word.to_owned() } else { format!("{cur} {word}") };
        if !cur.is_empty() && width(&next) > max_w {
            rows.push(std::mem::replace(&mut cur, word.to_owned()));
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() || rows.is_empty() {
        rows.push(cur);
    }
    if rows.len() > max_rows {
        let rest = rows.split_off(max_rows - 1).join(" ");
        rows.push(rest);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_is_one_piece() {
        assert_eq!(pieces("Hello world"), vec!["Hello world"]);
        assert!(!is_rtl("Hello هوا"));
        assert!(is_rtl("هوا Hello"));
    }

    #[test]
    fn arabic_stays_in_reading_order() {
        // The shaper reverses a right-to-left run itself.
        assert_eq!(pieces("يا ليل يا عين"), vec!["يا ليل يا عين"]);
        assert_eq!(pieces("هوا"), vec!["هوا"]);
    }

    #[test]
    fn mixed_lines() {
        // LTR title: Latin stays first, the Arabic word after it.
        assert_eq!(pieces("HAWA / هوا").concat(), "HAWA / هوا");
        // RTL line with an English word: the English word sits on the left.
        let p = pieces("حبيبي baby");
        assert_eq!(p.first().map(String::as_str), Some("baby"));
        assert_eq!(p.last().map(|s| s.trim()), Some("حبيبي"));
    }

    #[test]
    fn rows_keep_reading_order() {
        let r = rows("واحد اثنان ثلاثة", 10.0, 4, |s| s.chars().count() as f32);
        assert_eq!(r, vec!["واحد اثنان", "ثلاثة"]);
    }
}
