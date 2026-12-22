//! Staff, clef, key/time signature, header, direction, harmony, and barline rendering.

use crate::model::*;
use super::constants::*;
use super::glyphs::*;
use super::svg_builder::{SvgBuilder, vexflow_outline_to_svg};
use super::lyrics::font_for_text;

// ═══════════════════════════════════════════════════════════════════════
// Header rendering
// ═══════════════════════════════════════════════════════════════════════

pub(super) fn render_header(svg: &mut SvgBuilder, score: &Score, page_width: f64) {
    let center_x = page_width / 2.0;

    // Font selection is purely content-driven: CJK text → Noto Sans CJK, everything else → Edwin.
    // MusicXML-specified fonts are intentionally ignored for visual consistency.

    if let Some(ref title) = score.title {
        let size = score.title_style.as_ref().and_then(|s| s.font_size).unwrap_or(22.0);
        svg.styled_text(center_x, PAGE_MARGIN_TOP + 22.0, title, size, "bold",
                        HEADER_COLOR, "middle", Some(font_for_text(title)), None, None);
    }

    if let Some(ref subtitle) = score.subtitle {
        let size = score.subtitle_style.as_ref().and_then(|s| s.font_size).unwrap_or(14.0);
        svg.styled_text(center_x, PAGE_MARGIN_TOP + 40.0, subtitle, size, "normal",
                        HEADER_COLOR, "middle", Some(font_for_text(subtitle)), None, None);
    }

    if let Some(ref composer) = score.composer {
        let label = if let Some(ref arranger) = score.arranger {
            format!("{}\nArr. {}", composer, arranger)
        } else {
            composer.clone()
        };
        let size = score.composer_style.as_ref().and_then(|s| s.font_size).unwrap_or(11.0);
        svg.styled_text(page_width - PAGE_MARGIN_RIGHT, PAGE_MARGIN_TOP + 55.0,
                        &label, size, "normal", HEADER_COLOR, "end",
                        Some(font_for_text(&label)), None, None);
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Instrument name rendering
// ═══════════════════════════════════════════════════════════════════════

/// Render the instrument name to the left of the first system's staff.
///
/// Placed right-aligned just before the left margin, vertically centred on
/// the staff. Shown only on the first system — standard notation practice.
///
/// Label priority:
///   1. `part.abbreviation` if present and non-empty
///   2. First word of `part.name`, truncated to 9 chars
///
/// Generic auto-generated IDs (e.g. "P1", "P2") are skipped silently.
/// Returns true if the string looks like an auto-generated part ID
/// (e.g. "P1", "Part 1", bare digits).
fn is_auto_id(s: &str) -> bool {
    let s = s.trim();
    if s.is_empty() { return true; }
    if s.chars().all(|c| c.is_ascii_digit()) { return true; }
    if s.starts_with('P') && s[1..].chars().all(|c| c.is_ascii_digit()) { return true; }
    // "Part N" patterns
    let lower = s.to_lowercase();
    if lower.starts_with("part ") && lower[5..].trim().chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    false
}

/// Strip a trailing " (N)" or " N" numbering suffix added by notation apps
/// (e.g. "Piano (2)" → "Piano", "Violin 1" stays as-is because "1" is
/// meaningful there, but "(2)" is a duplicate-instrument marker).
fn strip_instrument_number_suffix(s: &str) -> &str {
    // Strip trailing " (N)" only — e.g. "Piano (2)"
    if let Some(pos) = s.rfind(" (") {
        let suffix = &s[pos..];
        // Check the suffix is " (" + digits + ")"
        let inner = suffix.trim_start_matches(" (").trim_end_matches(')');
        if !inner.is_empty() && inner.chars().all(|c| c.is_ascii_digit()) {
            return s[..pos].trim_end();
        }
    }
    s
}

pub(super) fn render_instrument_name(
    svg: &mut SvgBuilder,
    part: &crate::model::Part,
    staff_y: f64,
    num_staves: usize,
    staves_height: f64,
    is_first_system: bool,
    prefix_width: f64,
    use_jianpu: bool,
) {
    // On the first system prefer full part name (like MuseScore: "Soprano", "Violin", "Piano");
    // on continuation systems prefer abbreviation ("S.", "Vln.", "Pno.").
    let label: &str = if is_first_system {
        if !is_auto_id(&part.name) {
            &part.name
        } else if let Some(iname) = part.instrument_name.as_deref().filter(|s| !is_auto_id(s)) {
            iname
        } else if let Some(abbr) = part.abbreviation.as_deref().filter(|s| !is_auto_id(s)) {
            abbr
        } else {
            return;
        }
    } else if let Some(abbr) = part.abbreviation.as_deref().filter(|s| !is_auto_id(s)) {
        abbr
    } else if !is_auto_id(&part.name) {
        &part.name
    } else if let Some(iname) = part.instrument_name.as_deref().filter(|s| !is_auto_id(s)) {
        iname
    } else {
        return; // nothing useful to show
    };

    let label = strip_instrument_number_suffix(label.trim());
    if label.is_empty() { return; }

    // Build display text: use abbreviation as-is (already short);
    // for longer names take up to two words and truncate to 14 chars.
    let display: String = {
        let mut words = label.split_whitespace();
        let first = words.next().unwrap_or("");
        let second = words.next();
        let candidate = if let Some(w2) = second {
            // Skip purely-numeric second words like "Piano 2" → just "Piano"
            // but keep descriptive second words like "Alto Saxophone"
            if w2.chars().all(|c| c.is_ascii_digit() || c == '.') {
                first.to_string()
            } else {
                format!("{} {}", first, w2)
            }
        } else {
            first.to_string()
        };
        let max_chars = if is_first_system { 14 } else { 6 };
        if candidate.chars().count() <= max_chars {
            candidate
        } else {
            let mut s: String = candidate.chars().take(max_chars - 1).collect();
            s.push('.');
            s
        }
    };

    // Vertical centre across all staves in the part
    let center_y = staff_y + staves_height / 2.0 + 4.5; // +4.5 for optical baseline offset

    // Right-align cleanly just before the left barline / bracket / brace, matching engraved scores.
    // In jianpu, every system draws a winged bracket whose left edge sits at sys_prefix_x - 7.8.
    let right_pad = if use_jianpu {
        15.0
    } else if num_staves > 1 {
        14.0
    } else {
        8.0
    };
    let rx = PAGE_MARGIN_LEFT + prefix_width - right_pad;
    let font_size = if is_first_system { 12.5 } else { 11.5 };
    svg.elements.push(format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" \
         font-family=\"Georgia, 'Times New Roman', serif\" \
         font-size=\"{:.1}\" fill=\"#222222\" text-anchor=\"end\">{}</text>",
        rx, center_y, font_size, escape_xml(&display)
    ));
}

/// Render a dynamic marking (e.g. "mf", "mp", "f", "p") above or below the staff.
pub(super) fn render_dynamics(
    svg: &mut SvgBuilder,
    x: f64,
    staff_y: f64,
    dynamics: &str,
    placement: Option<&str>,
) {
    let y = if placement == Some("below") {
        staff_y + STAFF_HEIGHT + 16.0
    } else {
        staff_y - 10.0
    };
    svg.elements.push(format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" \
         font-family=\"Georgia, 'Times New Roman', serif\" \
         font-size=\"14\" font-weight=\"bold\" font-style=\"italic\" \
         fill=\"#000000\" text-anchor=\"middle\">{}</text>",
        x, y, escape_xml(dynamics)
    ));
}

/// Escape XML special characters in text content.
fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
     .replace('<', "&lt;")
     .replace('>', "&gt;")
     .replace('"', "&quot;")
}

// ═══════════════════════════════════════════════════════════════════════
// Staff rendering
// ═══════════════════════════════════════════════════════════════════════

pub(super) fn render_brace(svg: &mut SvgBuilder, x: f64, top_y: f64, bottom_y: f64) {
    // Calligraphic tapered grand-staff brace (pointed tips, thick expressive waist, pointed cusp).
    let mid_y = (top_y + bottom_y) / 2.0;
    let h = bottom_y - top_y;
    let w = BRACE_WIDTH + 1.5;

    let path = format!(
        "M{:.1},{:.1} \
         C{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} \
         C{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} \
         C{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} \
         C{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} Z",
        // Top tip -> outer curve down to middle cusp
        x, top_y,
        x - w * 1.15, top_y + h * 0.14,
        x - w * 0.15, mid_y - h * 0.14,
        x - w, mid_y,
        // Middle cusp -> outer curve down to bottom tip
        x - w * 0.15, mid_y + h * 0.14,
        x - w * 1.15, bottom_y - h * 0.14,
        x, bottom_y,
        // Bottom tip -> inner curve back up to middle cusp (narrower for tapered thickness)
        x - w * 0.78, bottom_y - h * 0.16,
        x + w * 0.10, mid_y + h * 0.13,
        x - w * 0.72, mid_y,
        // Middle cusp -> inner curve back up to top tip
        x + w * 0.10, mid_y - h * 0.13,
        x - w * 0.78, top_y + h * 0.16,
        x, top_y,
    );
    svg.path(&path, NOTE_COLOR, "none", 0.0);
}

/// Render an orchestral/choral winged bracket `[` to the left of grouped staves.
pub(super) fn render_bracket(svg: &mut SvgBuilder, x: f64, top_y: f64, bottom_y: f64) {
    let bx = x - 6.0;
    // Thick vertical spine
    svg.rect(bx - 1.8, top_y - 2.0, 3.6, (bottom_y - top_y) + 4.0, NOTE_COLOR, "none", 0.0);
    // Curved top wing
    let top_wing = format!(
        "M{:.1},{:.1} Q{:.1},{:.1} {:.1},{:.1} Q{:.1},{:.1} {:.1},{:.1} Z",
        bx - 1.8, top_y - 2.0,
        bx + 5.0, top_y - 3.5,
        bx + 9.5, top_y - 7.5,
        bx + 5.5, top_y - 0.5,
        bx + 1.8, top_y + 0.5,
    );
    svg.path(&top_wing, NOTE_COLOR, "none", 0.0);
    // Curved bottom wing
    let bot_wing = format!(
        "M{:.1},{:.1} Q{:.1},{:.1} {:.1},{:.1} Q{:.1},{:.1} {:.1},{:.1} Z",
        bx - 1.8, bottom_y + 2.0,
        bx + 5.0, bottom_y + 3.5,
        bx + 9.5, bottom_y + 7.5,
        bx + 5.5, bottom_y + 0.5,
        bx + 1.8, bottom_y - 0.5,
    );
    svg.path(&bot_wing, NOTE_COLOR, "none", 0.0);
}

pub(super) fn render_staff_lines(svg: &mut SvgBuilder, x1: f64, x2: f64, staff_y: f64) {
    for i in 0..5 {
        let y = staff_y + i as f64 * STAFF_LINE_SPACING;
        svg.line(x1, y, x2, y, STAFF_COLOR, STAFF_LINE_WIDTH);
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Clef rendering
// ═══════════════════════════════════════════════════════════════════════

pub(super) fn render_clef(svg: &mut SvgBuilder, x: f64, staff_y: f64, clef: &Clef) {
    match clef.sign.as_str() {
        "G" => {
            let cy = staff_y + 30.0;
            svg.treble_clef(x + 10.0, cy);
            if clef.octave_change == Some(-1) {
                svg.text(x + 10.0, staff_y + STAFF_HEIGHT + 16.0,
                         "8", 9.0, "normal", STAFF_COLOR, "middle", None);
            }
        }
        "F" => {
            let cy = staff_y + 10.0;
            svg.bass_clef(x + 10.0, cy);
        }
        "C" => {
            let line_y = staff_y + (5 - clef.line) as f64 * STAFF_LINE_SPACING;
            svg.alto_clef(x + 10.0, line_y);
        }
        _ => {}
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Key signature rendering
// ═══════════════════════════════════════════════════════════════════════

pub(super) fn render_key_signature(
    svg: &mut SvgBuilder, x: f64, staff_y: f64,
    key: &Key, clef: Option<&Clef>,
) {
    if key.fifths == 0 {
        return;
    }

    let is_treble = clef.map_or(true, |c| c.sign == "G");

    if key.fifths > 0 {
        let positions_treble: &[f64] = &[0.0, 15.0, -5.0, 10.0, 25.0, 5.0, 20.0];
        let positions_bass: &[f64]   = &[10.0, 25.0, 5.0, 20.0, 35.0, 15.0, 30.0];
        let positions = if is_treble { positions_treble } else { positions_bass };
        for i in 0..key.fifths.min(7) as usize {
            let sx = x + i as f64 * KEY_SIG_SHARP_SPACE;
            let sy = staff_y + positions[i];
            svg.sharp_glyph(sx, sy);
        }
    } else {
        let positions_treble: &[f64] = &[20.0, 5.0, 25.0, 10.0, 30.0, 15.0, 35.0];
        let positions_bass: &[f64]   = &[30.0, 15.0, 35.0, 20.0, 40.0, 25.0, 45.0];
        let positions = if is_treble { positions_treble } else { positions_bass };
        for i in 0..key.fifths.unsigned_abs().min(7) as usize {
            let sx = x + i as f64 * KEY_SIG_FLAT_SPACE;
            let sy = staff_y + positions[i];
            svg.flat_glyph(sx, sy);
        }
    }
}

/// Return staff-line positions (in half-space units) for sharp key signatures.
pub(super) fn sharp_positions(clef: Option<&Clef>) -> Vec<i32> {
    let is_treble = clef.map_or(true, |c| c.sign == "G");
    if is_treble {
        vec![0, 3, -1, 2, 5, 1, 4]
    } else {
        vec![2, 5, 1, 4, 7, 3, 6]
    }
}

/// Return staff-line positions (in half-space units) for flat key signatures.
pub(super) fn flat_positions(clef: Option<&Clef>) -> Vec<i32> {
    let is_treble = clef.map_or(true, |c| c.sign == "G");
    if is_treble {
        vec![4, 1, 5, 2, 6, 3, 7]
    } else {
        vec![6, 3, 7, 4, 8, 5, 9]
    }
}

/// Render a natural sign at the given position.
pub(super) fn render_natural_sign(svg: &mut SvgBuilder, x: f64, y: f64) {
    svg.natural_glyph(x, y);
}

// ═══════════════════════════════════════════════════════════════════════
// Tempo / direction rendering
// ═══════════════════════════════════════════════════════════════════════

pub(super) fn render_tempo_marking(svg: &mut SvgBuilder, x: f64, staff_y: f64, dir: &Direction, leading_words: Option<&str>) {
    let ty = staff_y - 18.0;

    let (bpm, beat_unit, dotted) = if let Some(ref metro) = dir.metronome {
        (metro.per_minute as f64, metro.beat_unit.as_str(), metro.dotted)
    } else if let Some(tempo) = dir.sound_tempo {
        (tempo, "quarter", false)
    } else {
        return;
    };

    let mut note_x = x;
    if let Some(words) = leading_words {
        if !words.is_empty() {
            svg.elements.push(format!(
                r#"<text x="{:.1}" y="{:.1}" font-family="Georgia, 'Times New Roman', serif" font-size="13" font-weight="bold" font-style="italic" fill="{}" text-anchor="start">{}</text>"#,
                note_x, ty + 3.0, NOTE_COLOR, escape_xml(words)
            ));
            note_x += words.chars().count() as f64 * 8.4 + 8.0;
        }
    }

    #[allow(unused_assignments)]
    let mut note_end_x = note_x;
    match beat_unit {
        "quarter" => {
            svg.elements.push(format!(
                "<ellipse cx=\"{:.1}\" cy=\"{:.1}\" rx=\"3.8\" ry=\"2.8\" fill=\"{}\" stroke=\"none\" transform=\"rotate(-15,{:.1},{:.1})\"/>",
                note_x + 3.8, ty, NOTE_COLOR, note_x + 3.8, ty
            ));
            svg.line(note_x + 7.0, ty, note_x + 7.0, ty - 16.0, NOTE_COLOR, 1.0);
            note_end_x = note_x + 10.0;
        }
        "half" => {
            svg.elements.push(format!(
                "<ellipse cx=\"{:.1}\" cy=\"{:.1}\" rx=\"3.8\" ry=\"2.8\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\" transform=\"rotate(-15,{:.1},{:.1})\"/>",
                note_x + 3.8, ty, NOTE_COLOR, note_x + 3.8, ty
            ));
            svg.line(note_x + 7.0, ty, note_x + 7.0, ty - 16.0, NOTE_COLOR, 1.0);
            note_end_x = note_x + 10.0;
        }
        "eighth" => {
            svg.elements.push(format!(
                "<ellipse cx=\"{:.1}\" cy=\"{:.1}\" rx=\"3.8\" ry=\"2.8\" fill=\"{}\" stroke=\"none\" transform=\"rotate(-15,{:.1},{:.1})\"/>",
                note_x + 3.8, ty, NOTE_COLOR, note_x + 3.8, ty
            ));
            svg.line(note_x + 7.0, ty, note_x + 7.0, ty - 16.0, NOTE_COLOR, 1.0);
            svg.elements.push(format!(
                "<path d=\"M{:.1},{:.1} c 0.7,1.4 2.8,3.5 5,7 c 1.4,2.1 1.4,4.2 -0.7,5.6\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.0\"/>",
                note_x + 7.0, ty - 16.0, NOTE_COLOR
            ));
            note_end_x = note_x + 14.0;
        }
        "whole" => {
            svg.elements.push(format!(
                "<ellipse cx=\"{:.1}\" cy=\"{:.1}\" rx=\"4.5\" ry=\"3.0\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\" transform=\"rotate(-15,{:.1},{:.1})\"/>",
                note_x + 4.5, ty, NOTE_COLOR, note_x + 4.5, ty
            ));
            note_end_x = note_x + 11.0;
        }
        _ => {
            svg.elements.push(format!(
                "<ellipse cx=\"{:.1}\" cy=\"{:.1}\" rx=\"3.8\" ry=\"2.8\" fill=\"{}\" stroke=\"none\" transform=\"rotate(-15,{:.1},{:.1})\"/>",
                note_x + 3.8, ty, NOTE_COLOR, note_x + 3.8, ty
            ));
            svg.line(note_x + 7.0, ty, note_x + 7.0, ty - 16.0, NOTE_COLOR, 1.0);
            note_end_x = note_x + 10.0;
        }
    }

    if dotted {
        svg.elements.push(format!(
            "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"1.2\" fill=\"{}\"/>",
            note_end_x, ty - 1.0, NOTE_COLOR
        ));
        note_end_x += 3.0;
    }

    if !bpm.is_finite() || bpm <= 0.0 {
        return;
    }
    let text = format!(" = {}", bpm.round() as i32);
    svg.text(note_end_x, ty + 3.0, &text, 12.0, "bold", NOTE_COLOR, "start", None);
}

pub(super) fn render_segno(svg: &mut SvgBuilder, x: f64, staff_y: f64) {
    let y = staff_y - 14.0;
    let path = vexflow_outline_to_svg(SEGNO_GLYPH, SEGNO_GLYPH_SCALE, x, y);
    svg.path(&path, NOTE_COLOR, NOTE_COLOR, 0.3);
}

pub(super) fn render_coda(svg: &mut SvgBuilder, x: f64, staff_y: f64) {
    let y = staff_y - 14.0;
    let path = vexflow_outline_to_svg(CODA_GLYPH, CODA_GLYPH_SCALE, x, y);
    svg.path(&path, NOTE_COLOR, NOTE_COLOR, 0.3);
}

/// Check whether a text string is a jump/navigation instruction.
pub(super) fn is_jump_text(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    lower.starts_with("d.c.")
        || lower.starts_with("d.s.")
        || lower.starts_with("d. c.")
        || lower.starts_with("d. s.")
        || lower == "fine"
        || lower.starts_with("to coda")
        || lower.starts_with("tocoda")
        || lower == "coda"
        || lower == "segno"
        || lower.starts_with("da capo")
        || lower.starts_with("dal segno")
}

pub(super) fn render_jump_text(svg: &mut SvgBuilder, x: f64, staff_y: f64, dir_words_y: f64, placement: Option<&str>, text: &str, line_idx: usize) {
    use super::lyrics::DIRECTION_WORDS_LINE_HEIGHT;
    let below = placement == Some("below");
    let line_offset = line_idx as f64 * DIRECTION_WORDS_LINE_HEIGHT;
    let y = if below {
        dir_words_y + line_offset
    } else {
        staff_y + CHORD_SYMBOL_OFFSET_Y - 14.0 - line_offset
    };
    svg.elements.push(format!(
        r#"<text x="{:.1}" y="{:.1}" font-family="Times New Roman, Times, serif" font-size="13" font-weight="bold" font-style="italic" fill="{}" text-anchor="end">{}</text>"#,
        x, y, NOTE_COLOR,
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    ));
}

pub(super) fn render_direction_words(svg: &mut SvgBuilder, x: f64, staff_y: f64, dir_words_y: f64, dir: &Direction, line_idx: usize) {
    use super::lyrics::DIRECTION_WORDS_LINE_HEIGHT;
    if let Some(ref text) = dir.words {
        if text.is_empty() { return; }
        let below = dir.placement.as_deref() == Some("below");
        let line_offset = line_idx as f64 * DIRECTION_WORDS_LINE_HEIGHT;
        let y = if below {
            dir_words_y + line_offset
        } else {
            staff_y + CHORD_SYMBOL_OFFSET_Y - 14.0 - line_offset
        };

        let (weight, style) = match dir.words_font_style.as_deref() {
            Some("bold italic") => ("bold", "italic"),
            Some("bold") => ("bold", "normal"),
            Some("italic") => ("normal", "italic"),
            _ => ("normal", "normal"),
        };

        svg.elements.push(format!(
            r#"<text x="{:.1}" y="{:.1}" font-family="Times New Roman, Times, serif" font-size="12" font-weight="{}" font-style="{}" fill="{}" text-anchor="start">{}</text>"#,
            x + 4.0, y, weight, style, NOTE_COLOR,
            text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
        ));
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Time signature rendering
// ═══════════════════════════════════════════════════════════════════════

pub(super) fn render_time_signature(svg: &mut SvgBuilder, x: f64, staff_y: f64, time: &TimeSignature) {
    let s = TIMESIG_GLYPH_SCALE;
    let top_y = staff_y + 2.0 * STAFF_LINE_SPACING;
    let bot_y = staff_y + 4.0 * STAFF_LINE_SPACING;

    let top_width = timesig_number_width(time.beats);
    let bot_width = timesig_number_width(time.beat_type);
    let max_width = top_width.max(bot_width);

    let top_start_x = x + (max_width - top_width) / 2.0;
    render_timesig_number(svg, top_start_x, top_y, time.beats, s);

    let bot_start_x = x + (max_width - bot_width) / 2.0;
    render_timesig_number(svg, bot_start_x, bot_y, time.beat_type, s);
}

/// Jianpu time signature: stacked numerator/denominator with a short horizontal dash between them.
///
/// Jianpu has no staff lines, so the staff's middle line that normally separates the two numbers
/// is missing. The dash restores that separation so stacked time-signature digits are not mistaken
/// for nearby chord notes. Vertical centre is the jianpu digit centre (`staff_y + STAFF_HEIGHT / 2`).
pub(super) fn render_time_signature_jianpu(svg: &mut SvgBuilder, x: f64, staff_y: f64, time: &TimeSignature) {
    const JIANPU_TIMESIG_GAP: f64 = 3.0; // clearance between each number and the dash
    const JIANPU_TIMESIG_DASH_WIDTH: f64 = 1.6;
    let s = TIMESIG_GLYPH_SCALE;
    let center_y = staff_y + STAFF_HEIGHT / 2.0;
    // Digit glyphs sit with their baseline on `y` and extend upward by ~19px (font units 673 × scale).
    let top_y = center_y - JIANPU_TIMESIG_GAP;
    let bot_y = center_y + STAFF_HEIGHT / 2.0 + JIANPU_TIMESIG_GAP;

    let top_width = timesig_number_width(time.beats);
    let bot_width = timesig_number_width(time.beat_type);
    let max_width = top_width.max(bot_width);

    let top_start_x = x + (max_width - top_width) / 2.0;
    render_timesig_number(svg, top_start_x, top_y, time.beats, s);

    let bot_start_x = x + (max_width - bot_width) / 2.0;
    render_timesig_number(svg, bot_start_x, bot_y, time.beat_type, s);

    // Short dash spanning the numeral width, centred between numerator and denominator.
    svg.line(
        x - 1.0,
        center_y,
        x + max_width + 1.0,
        center_y,
        NOTE_COLOR,
        JIANPU_TIMESIG_DASH_WIDTH,
    );
}

fn render_timesig_number(svg: &mut SvgBuilder, mut x: f64, y: f64, n: i32, scale: f64) {
    let digits: Vec<u32> = if n == 0 {
        vec![0]
    } else {
        let mut d = Vec::new();
        let mut v = n.unsigned_abs();
        while v > 0 {
            d.push(v % 10);
            v /= 10;
        }
        d.reverse();
        d
    };

    for &d in &digits {
        let outline = timesig_digit_glyph(d);
        let path = vexflow_outline_to_svg(outline, scale, x, y);
        svg.path(&path, NOTE_COLOR, "none", 0.0);
        x += TIMESIG_DIGIT_HA[d as usize] * scale;
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Harmony (chord symbol) rendering
// ═══════════════════════════════════════════════════════════════════════

pub(super) fn render_harmonies(
    svg: &mut SvgBuilder, measure: &Measure,
    mx: f64, mw: f64, staff_y: f64,
    beat_x_map: &[(f64, f64)],
) {
    if measure.harmonies.is_empty() {
        return;
    }

    let first_x = beat_x_map.first().map_or(mx + 14.0, |b| b.1 - NOTEHEAD_RX);
    let n = measure.harmonies.len();
    let has_above_dynamics = measure.directions.iter().any(|d| {
        d.dynamics.is_some() && d.placement.as_deref() != Some("below")
    });
    let y_extra = if has_above_dynamics { -8.0 } else { 0.0 };

    for (i, harmony) in measure.harmonies.iter().enumerate() {
        let x = if i == 0 {
            first_x
        } else {
            let span = (mx + mw - first_x).max(20.0);
            first_x + span * (i as f64 / n as f64)
        };
        let y = staff_y + CHORD_SYMBOL_OFFSET_Y + y_extra;

        let kind_str = match harmony.kind.as_str() {
            "major" => "",
            "minor" => "m",
            "dominant" => "7",
            "dominant-seventh" => "7",
            "major-seventh" => "maj7",
            "minor-seventh" => "m7",
            "diminished" => "dim",
            "augmented" => "aug",
            "half-diminished" => "m7b5",
            other => other,
        };

        let alter_str = match harmony.root.alter {
            Some(a) if a > 0.0 => "#",
            Some(a) if a < 0.0 => "b",
            _ => "",
        };

        let label = format!("{}{}{}", harmony.root.step, alter_str, kind_str);
        svg.chord_text(x, y, &label, 12.0, CHORD_COLOR);
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Barline rendering
// ═══════════════════════════════════════════════════════════════════════

pub(super) fn render_barlines(
    svg: &mut SvgBuilder, measure: &Measure,
    mx: f64, mw: f64, staff_y: f64,
) {
    for barline in &measure.barlines {
        let bx = match barline.location.as_str() {
            "left" => mx,
            "right" => mx + mw,
            _ => mx + mw,
        };

        match barline.bar_style.as_deref() {
            Some("heavy-light") => {
                svg.line(bx, staff_y, bx, staff_y + STAFF_HEIGHT, BARLINE_COLOR, 3.0);
                svg.line(bx + 5.0, staff_y, bx + 5.0, staff_y + STAFF_HEIGHT, BARLINE_COLOR, BARLINE_WIDTH);
                // Dots only when this is also a forward-repeat barline.
                if barline.repeat.as_ref().map_or(false, |r| r.direction == "forward") {
                    svg.circle(bx + 10.0, staff_y + 15.0, 2.0, BARLINE_COLOR);
                    svg.circle(bx + 10.0, staff_y + 25.0, 2.0, BARLINE_COLOR);
                }
            }
            Some("light-heavy") => {
                // Dots only when this is also a backward-repeat barline.
                if barline.repeat.as_ref().map_or(false, |r| r.direction == "backward") {
                    svg.circle(bx - 10.0, staff_y + 15.0, 2.0, BARLINE_COLOR);
                    svg.circle(bx - 10.0, staff_y + 25.0, 2.0, BARLINE_COLOR);
                }
                svg.line(bx - 5.0, staff_y, bx - 5.0, staff_y + STAFF_HEIGHT, BARLINE_COLOR, BARLINE_WIDTH);
                svg.line(bx, staff_y, bx, staff_y + STAFF_HEIGHT, BARLINE_COLOR, 3.0);
            }
            Some("light-light") => {
                svg.line(bx - 2.0, staff_y, bx - 2.0, staff_y + STAFF_HEIGHT, BARLINE_COLOR, BARLINE_WIDTH);
                svg.line(bx + 2.0, staff_y, bx + 2.0, staff_y + STAFF_HEIGHT, BARLINE_COLOR, BARLINE_WIDTH);
            }
            _ => {
                if let Some(ref repeat) = barline.repeat {
                    match repeat.direction.as_str() {
                        "forward" => {
                            svg.line(bx, staff_y, bx, staff_y + STAFF_HEIGHT, BARLINE_COLOR, 3.0);
                            svg.line(bx + 5.0, staff_y, bx + 5.0, staff_y + STAFF_HEIGHT, BARLINE_COLOR, BARLINE_WIDTH);
                            svg.circle(bx + 10.0, staff_y + 15.0, 2.0, BARLINE_COLOR);
                            svg.circle(bx + 10.0, staff_y + 25.0, 2.0, BARLINE_COLOR);
                        }
                        "backward" => {
                            svg.circle(bx - 10.0, staff_y + 15.0, 2.0, BARLINE_COLOR);
                            svg.circle(bx - 10.0, staff_y + 25.0, 2.0, BARLINE_COLOR);
                            svg.line(bx - 5.0, staff_y, bx - 5.0, staff_y + STAFF_HEIGHT, BARLINE_COLOR, BARLINE_WIDTH);
                            svg.line(bx, staff_y, bx, staff_y + STAFF_HEIGHT, BARLINE_COLOR, 3.0);
                        }
                        _ => {}
                    }
                }
            }
        }

        if let Some(ref ending) = barline.ending {
            if ending.ending_type == "start" {
                let text = ending.text.as_deref()
                    .unwrap_or(&ending.number);
                svg.text(bx + 5.0, staff_y - 10.0,
                         &format!("{}.", text), 10.0, "normal", BARLINE_COLOR, "start", None);
                svg.line(bx, staff_y - 5.0, bx, staff_y - 15.0, BARLINE_COLOR, BARLINE_WIDTH);
                svg.line(bx, staff_y - 15.0, bx + mw, staff_y - 15.0, BARLINE_COLOR, BARLINE_WIDTH);
            }
        }
    }
}

/// Render special barlines (double, final, repeat, volta brackets) for a single-line Jianpu staff
/// per GB/T 46845—2025 §5.2.4(b)–(c), §5.5.3, §5.8.2.2, and §5.8.2.3.2:
/// - Barline vertical height matches the digit font size (centered on `staff_y + STAFF_HEIGHT / 2.0`).
/// - Drawn per single-line staff individually (never connecting across staves).
/// - Opening forward repeat at piece start (`measure_idx == 0`) is omitted (§5.8.2.2b).
/// - Left forward repeat sits to the right of a time signature when both appear (`left_repeat_x`, §5.8.2.2a).
/// - Volta ending numbers are rendered in italic (`1.`, `2.`, §5.8.2.3.2).
pub(super) fn render_barlines_jianpu(
    svg: &mut SvgBuilder,
    measure: &Measure,
    measure_idx: usize,
    mx: f64,
    mw: f64,
    staff_y: f64,
    left_repeat_x: f64,
    half_height: f64,
) {
    let center_y = staff_y + STAFF_HEIGHT / 2.0;
    let top_y = center_y - half_height;
    let bot_y = center_y + half_height;

    for barline in &measure.barlines {
        let is_left = barline.location == "left";
        let is_forward_repeat = barline.repeat.as_ref().map_or(false, |r| r.direction == "forward");
        let is_backward_repeat = barline.repeat.as_ref().map_or(false, |r| r.direction == "backward");

        // §5.8.2.2(b): omit opening forward repeat at the very start of the piece.
        if measure_idx == 0 && is_left && is_forward_repeat {
            continue;
        }

        let bx = if is_left {
            if is_forward_repeat { left_repeat_x } else { mx }
        } else {
            mx + mw
        };

        match barline.bar_style.as_deref() {
            Some("heavy-light") => {
                svg.line(bx, top_y, bx, bot_y, BARLINE_COLOR, 3.0);
                svg.line(bx + 5.0, top_y, bx + 5.0, bot_y, BARLINE_COLOR, BARLINE_WIDTH);
                if is_forward_repeat {
                    svg.circle(bx + 9.5, center_y - 4.0, 1.8, BARLINE_COLOR);
                    svg.circle(bx + 9.5, center_y + 4.0, 1.8, BARLINE_COLOR);
                }
            }
            Some("light-heavy") => {
                if is_backward_repeat {
                    svg.circle(bx - 9.5, center_y - 4.0, 1.8, BARLINE_COLOR);
                    svg.circle(bx - 9.5, center_y + 4.0, 1.8, BARLINE_COLOR);
                }
                svg.line(bx - 5.0, top_y, bx - 5.0, bot_y, BARLINE_COLOR, BARLINE_WIDTH);
                svg.line(bx, top_y, bx, bot_y, BARLINE_COLOR, 3.0);
            }
            Some("light-light") => {
                svg.line(bx - 2.0, top_y, bx - 2.0, bot_y, BARLINE_COLOR, BARLINE_WIDTH);
                svg.line(bx + 2.0, top_y, bx + 2.0, bot_y, BARLINE_COLOR, BARLINE_WIDTH);
            }
            _ => {
                if is_forward_repeat {
                    svg.line(bx, top_y, bx, bot_y, BARLINE_COLOR, 3.0);
                    svg.line(bx + 5.0, top_y, bx + 5.0, bot_y, BARLINE_COLOR, BARLINE_WIDTH);
                    svg.circle(bx + 9.5, center_y - 4.0, 1.8, BARLINE_COLOR);
                    svg.circle(bx + 9.5, center_y + 4.0, 1.8, BARLINE_COLOR);
                } else if is_backward_repeat {
                    svg.circle(bx - 9.5, center_y - 4.0, 1.8, BARLINE_COLOR);
                    svg.circle(bx - 9.5, center_y + 4.0, 1.8, BARLINE_COLOR);
                    svg.line(bx - 5.0, top_y, bx - 5.0, bot_y, BARLINE_COLOR, BARLINE_WIDTH);
                    svg.line(bx, top_y, bx, bot_y, BARLINE_COLOR, 3.0);
                }
            }
        }

        if let Some(ref ending) = barline.ending {
            if ending.ending_type == "start" {
                let text = ending.text.as_deref().unwrap_or(&ending.number);
                svg.styled_text(
                    mx + 5.0,
                    staff_y - 10.0,
                    &format!("{}.", text),
                    10.5,
                    "normal",
                    BARLINE_COLOR,
                    "start",
                    None,
                    Some("italic"),
                    None,
                );
                svg.line(mx, staff_y - 5.0, mx, staff_y - 15.0, BARLINE_COLOR, BARLINE_WIDTH);
                svg.line(mx, staff_y - 15.0, mx + mw, staff_y - 15.0, BARLINE_COLOR, BARLINE_WIDTH);
            }
        }
    }
}
