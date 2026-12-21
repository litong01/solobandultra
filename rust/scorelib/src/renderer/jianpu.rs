//! Jianpu (numbered musical notation) rendering.
//!
//! **Melody only:** We render only the top layer (voice 1). At each position we consider only
//! voice-1 notes; if voice 1 has a chord we pick the highest pitch. Other voices are ignored.
//! For full chord display, use staff notation.
//!
//! Conventions (key-based movable do), aligned with sample.rs reference:
//! - Digits 1–7 = scale degrees (do, re, mi, fa, sol, la, si). 0 = rest.
//! - Key sets which pitch is 1 (e.g. C major → C=1, G major → G=1). Mode (major/minor/etc.) changes the scale.
//! - Dots above/below = octave (one dot above = one octave higher, etc.).
//! - Underlines = duration beams (one line = eighth, two = sixteenth, three = 32nd); drawn as continuous spans per voice.
//! - Dot after number = dotted (add half); dash after = lengthen (half, whole).
//! - ^ and _ (and ^^, __) before the number for accidentals (sharp and flat).

use crate::model::{Pitch, Score};
use super::constants::*;
use super::svg_builder::SvgBuilder;
use super::tuplet::find_tuplet_groups;

/// Default fallback voice number for melody (top layer) in single-staff / voice-1 scores.
const TOP_VOICE: i32 = 1;

/// Determine the primary (melody/top-layer) voice for a given staff in a measure.
/// MusicXML commonly assigns voices 1–4 to staff 1, 5–8 to staff 2, etc.
/// Prefer `(staff - 1) * 4 + 1` when present on this staff; otherwise fall back to the
/// lowest voice number present on this staff (or `TOP_VOICE` if empty).
#[allow(dead_code)]
pub(super) fn primary_voice_for_staff(measure: &crate::model::Measure, staff_filter: i32) -> i32 {
    let preferred = (staff_filter.max(1) - 1) * 4 + 1;
    let mut min_voice: Option<i32> = None;
    for n in &measure.notes {
        if n.staff.unwrap_or(1) != staff_filter {
            continue;
        }
        let v = n.voice.unwrap_or(TOP_VOICE);
        if v == preferred {
            return preferred;
        }
        min_voice = Some(match min_voice {
            Some(cur) => cur.min(v),
            None => v,
        });
    }
    min_voice.unwrap_or(TOP_VOICE)
}

/// Default font size for Jianpu digits. Exposed so the lyrics path can shift by half note width when needed.
pub(super) const JIANPU_FONT_SIZE: f64 = 22.0;
/// Font size for grace notes (one size smaller than main; drawn above the principal).
const JIANPU_GRACE_FONT_SIZE: f64 = 10.0;
/// Vertical gap between bottom of grace and top of main note (px).
const JIANPU_GRACE_MAIN_GAP: f64 = 1.0;

/// One fixed width for every note head (0–7), excluding duration suffix (e.g. "." or " -").
/// In jianpu, all note heads are designed to occupy the same visual width; we use the font size.
#[cfg(test)]
pub(super) fn jianpu_note_head_width(font_size: f64) -> f64 {
    font_size
}

/// Key label font size (e.g. "1 = C").
const JIANPU_KEY_LABEL_FONT: f64 = 14.0;
/// Key fifths (e.g. 0 = C, 1 = G) to root pitch class in semitones (0–11).
#[inline]
fn key_root_semitone(fifths: i32) -> i32 {
    (7 * fifths).rem_euclid(12)
}

/// Map a semitone (0–11) to key-signature fifths. Used to get concert key for scale-degree mapping.
fn semitone_to_fifths(semi: i32) -> i32 {
    match semi.rem_euclid(12) {
        0 => 0,   // C
        1 => -5,  // Db
        2 => 2,   // D
        3 => -3,  // Eb
        4 => 4,   // E
        5 => -1,  // F
        6 => -6,  // Gb
        7 => 1,   // G
        8 => -4,  // Ab
        9 => 3,   // A
        10 => -2, // Bb
        11 => 5,  // B
        _ => 0,
    }
}

/// Concert key fifths for scale-degree mapping. When the score is transposed, we map notes to
/// scale degrees in the *concert* key so the displayed digit matches what the player plays
/// (e.g. transpose +1: note shows 4 so they play 4, no mental conversion).
pub(super) fn concert_key_fifths_for_degree(display_key_fifths: i32, transpose_semitones: i32) -> i32 {
    if transpose_semitones == 0 {
        return display_key_fifths;
    }
    let display_root = key_root_semitone(display_key_fifths);
    let concert_root = (display_root - transpose_semitones).rem_euclid(12);
    semitone_to_fifths(concert_root)
}

/// Scale intervals for each mode (semitone steps from tonic). Same as sample.rs.
fn mode_intervals(mode: Option<&str>) -> [u8; 7] {
    match mode.map(|s| s.to_lowercase()).as_deref() {
        Some("minor") => [0, 2, 3, 5, 7, 8, 10],
        Some("dorian") => [0, 2, 3, 5, 7, 9, 10],
        Some("mixolydian") => [0, 2, 4, 5, 7, 9, 10],
        _ => [0, 2, 4, 5, 7, 9, 11], // major
    }
}

/// Build the 7 pitch classes (0–11) for the current key. Same as sample build_scale_for_mode.
fn build_scale(tonic_pc: i32, mode: Option<&str>) -> [u8; 7] {
    let intervals = mode_intervals(mode);
    let mut scale = [0u8; 7];
    for (i, &step) in intervals.iter().enumerate() {
        scale[i] = ((tonic_pc + step as i32).rem_euclid(12)) as u8;
    }
    scale
}

/// Find the closest scale degree (1–7) and accidental offset (-2..=2) for a note pitch class. Same as sample find_scale_degree.
fn find_scale_degree(note_pc: u8, scale: &[u8; 7]) -> (usize, i8) {
    let note_pc_i = note_pc as i8;
    let mut best_degree = 0usize;
    let mut best_offset: i8 = 127;

    for (d, &target_pc) in scale.iter().enumerate() {
        let target = target_pc as i8;
        let diff_raw = note_pc_i - target;
        let diff_mod = ((diff_raw % 12) + 12) % 12;
        let diff_mod = diff_mod as i8;
        let offset = if diff_mod <= 6 { diff_mod } else { diff_mod - 12 };

        if offset.abs() < best_offset.abs()
            || (offset.abs() == best_offset.abs() && offset < 0 && d > best_degree)
        {
            // Prefer higher degree with flat (e.g. 4_ over 3^) when tied, so digit reflects transposed note.
            best_offset = offset;
            best_degree = d;
        }
    }
    (best_degree, best_offset)
}

/// Accidental symbol for scale-degree offset. Use ^ and _ (not # and b) so the glyphs stay small.
fn accidental_symbol(offset: i8) -> &'static str {
    match offset {
        0 => "",
        1 => "^",
        -1 => "_",
        2 => "^^",
        -2 => "__",
        _ => "?",
    }
}

/// Map semitone offset from root (0–11) to (degree 1–7, accidental) for major only.
fn semitone_to_degree_acc(semi: i32) -> (u8, Option<&'static str>) {
    let s = semi.rem_euclid(12);
    match s {
        0 => (1, None),
        1 => (1, Some("^")),
        2 => (2, None),
        3 => (2, Some("^")),
        4 => (3, None),
        5 => (4, None),
        6 => (4, Some("^")), // or b5; ^4 is common
        7 => (5, None),
        8 => (5, Some("^")),
        9 => (6, None),
        10 => (6, Some("^")),
        11 => (7, None), // diatonic major 7th (si)
        _ => (1, None),
    }
}

/// Standard middle-octave `do` (中音 1) MIDI note for a key per GB/T 46845—2025 §6.2.7.
/// Keys C..G (pitch classes 0..=7) anchor middle `1` in octave 4 (C4=60..G4=67);
/// keys Ab..B (pitch classes 8..=11) anchor middle `1` in octave 3 (Ab3=56..B3=59),
/// keeping the middle octave centered around the vocal/treble register and preventing
/// octave dots from jumping mid-scale.
#[inline]
fn middle_do_midi_for_key(key_fifths: i32) -> i32 {
    let root = key_root_semitone(key_fifths);
    if root <= 7 {
        60 + root
    } else {
        48 + root
    }
}

/// Convert pitch and key to Jianpu digit (1–7), octave dots, and chromatic offset (-2..=2).
pub(super) fn pitch_to_jianpu_parts(
    pitch: &Pitch,
    key_fifths: i32,
    key_mode: Option<&str>,
) -> (u8, i32, i8) {
    let midi = pitch.to_midi();
    let pitch_class = (midi.rem_euclid(12)) as u8;
    let root = key_root_semitone(key_fifths);

    let (degree, offset) = if key_mode.is_some() {
        let scale = build_scale(root, key_mode);
        let (degree_index, offset) = find_scale_degree(pitch_class, &scale);
        ((degree_index + 1) as u8, offset)
    } else {
        let semi = (pitch_class as i32 - root).rem_euclid(12);
        let (d, acc) = semitone_to_degree_acc(semi);
        let off = match acc {
            Some("^") => 1,
            Some("_") => -1,
            Some("^^") => 2,
            Some("__") => -2,
            _ => 0,
        };
        (d, off)
    };

    let middle_do = middle_do_midi_for_key(key_fifths);
    let octave_dots = (midi - middle_do).div_euclid(12).clamp(-4, 4);

    (degree, octave_dots, offset)
}

/// Convert pitch and key to Jianpu digit (1–7), octave dots, and accidental string.
/// Uses mode-aware scale degree when key_mode is provided; otherwise major-only.
pub(super) fn pitch_to_jianpu(
    pitch: &Pitch,
    key_fifths: i32,
    key_mode: Option<&str>,
) -> (u8, i32, Option<&'static str>) {
    let (degree, octave_dots, offset) = pitch_to_jianpu_parts(pitch, key_fifths, key_mode);
    let acc = accidental_symbol(offset);
    let acc_opt = if acc.is_empty() { None } else { Some(acc) };
    (degree, octave_dots, acc_opt)
}

/// Epsilon for duration comparison (avoids floating point noise).
const DURATION_EPS: f64 = 0.01;

/// Duration in quarter notes to underline count (0–3): eighth=1, sixteenth=2, 32nd=3.
/// Accounts for dotted notes (dividing by 1.5 to recover the base undotted value) and optional
/// MusicXML `note_type` so dotted eighths (0.75) and tuplets (e.g. eighth triplet = 0.333)
/// always receive the exact right number of underlines.
fn duration_to_underline_count_with_type(
    duration_quarters: f64,
    dot: bool,
    note_type: Option<&str>,
) -> u8 {
    if let Some(nt) = note_type {
        match nt {
            "whole" | "breve" | "half" | "quarter" => return 0,
            "eighth" => return 1,
            "16th" => return 2,
            "32nd" | "64th" | "128th" => return 3,
            _ => {}
        }
    }
    let raw = duration_quarters.max(0.0);
    let base = if dot && raw < 1.99 { raw / 1.5 } else { raw };
    if base <= 0.14 + DURATION_EPS {
        3
    } else if base <= 0.28 + DURATION_EPS {
        2
    } else if base <= 0.56 + DURATION_EPS {
        1
    } else {
        0
    }
}

/// Duration in quarter notes to Jianpu duration style: underlines (0–3), suffix dot, suffix dashes.
/// Half = 1 dash (`X -`), dotted half = 2 dashes (`X - -`), whole = 3 dashes (`X - - -`),
/// dotted whole = 5 dashes (`X - - - - -`) per GB/T 46845—2025 §6.3.8.6.
/// When using dashes (half or longer), we render as 1/4 note + dashes only — no dot.
pub(super) fn duration_to_jianpu_for_note(
    duration_quarters: f64,
    dot: bool,
    note_type: Option<&str>,
) -> (u8, bool, u8) {
    let underlines = duration_to_underline_count_with_type(duration_quarters, dot, note_type);
    let suffix_dashes = if duration_quarters >= 5.99 || (dot && duration_quarters >= 3.99) {
        5 // dotted whole: 1/4 note + five dashes (§6.3.8.6b)
    } else if duration_quarters >= 3.99 {
        3 // whole: 1/4 note + three dashes
    } else if duration_quarters >= 2.99 || (dot && duration_quarters >= 1.99) {
        2 // 3 beats (dotted half): 1/4 note + two dashes (§6.3.8.6a)
    } else if duration_quarters >= 1.99 {
        1 // half: 1/4 note + one dash
    } else {
        0
    };
    let suffix_dot = if suffix_dashes > 0 { false } else { dot };
    (underlines, suffix_dot, suffix_dashes)
}

/// Backward-compatible wrapper without `note_type`.
pub(super) fn duration_to_jianpu(
    duration_quarters: f64,
    dot: bool,
) -> (u8, bool, u8) {
    duration_to_jianpu_for_note(duration_quarters, dot, None)
}

/// Duration in quarter notes to Jianpu rest style per GB/T 46845—2025 §6.3.7.2 & §6.3.8.5–6:
/// returns `(underlines, suffix_dot, extra_zeros)`.
/// Rests NEVER use dashes (`-`); rests longer than a quarter repeat `0` (`0 0`, `0 0 0`, `0 0 0 0`).
pub(super) fn rest_to_jianpu(
    duration_quarters: f64,
    dot: bool,
    note_type: Option<&str>,
) -> (u8, bool, u8) {
    duration_to_jianpu_for_note(duration_quarters, dot, note_type)
}

/// Slot count for width estimation and even spacing: whole = 4, half dotted = 3, half = 2,
/// quarter or any duration smaller than quarter = 1. Kept for test compatibility.
#[allow(dead_code)]
pub(super) fn slot_count_for_duration(duration_quarters: f64) -> f64 {
    if duration_quarters >= 4.0 - DURATION_EPS {
        4.0
    } else if duration_quarters >= 3.0 - DURATION_EPS {
        3.0 // half dotted
    } else if duration_quarters >= 2.0 - DURATION_EPS {
        2.0 // half
    } else {
        1.0 // quarter, dotted quarter, eighth, 16th, etc.
    }
}

/// Approximate pixel width of the duration suffix (e.g. " -", " - - -", ".") that extends right of the note head.
#[allow(dead_code)]
pub(super) fn jianpu_duration_suffix_width(duration_quarters: f64, dot: bool) -> f64 {
    let (_, suffix_dot, suffix_dashes) = duration_to_jianpu(duration_quarters, dot);
    let mut w = 0.0;
    if suffix_dot {
        w += 4.0; // "."
    }
    match suffix_dashes {
        1 => w += 10.0,  // " -"
        2 => w += 16.0,  // " - -"
        3 => w += 22.0,  // " - - -"
        _ => {}
    }
    w
}

/// Draw a compact SVG sharp sign centered around (cx, cy), scaled by `s` (1.0 at JIANPU_FONT_SIZE = 22).
fn draw_jianpu_sharp(svg: &mut SvgBuilder, cx: f64, cy: f64, s: f64) {
    let sw = (0.9 * s).max(0.5);
    let dx = 1.2 * s;
    let dy = 3.5 * s;
    let hx = 2.4 * s;
    let hy = 1.1 * s;
    let tilt = 0.5 * s;
    svg.line(cx - dx, cy - dy, cx - dx, cy + dy, NOTE_COLOR, sw);
    svg.line(cx + dx, cy - dy, cx + dx, cy + dy, NOTE_COLOR, sw);
    svg.line(cx - hx, cy - hy + tilt, cx + hx, cy - hy - tilt, NOTE_COLOR, sw);
    svg.line(cx - hx, cy + hy + tilt, cx + hx, cy + hy - tilt, NOTE_COLOR, sw);
}

/// Draw a compact SVG flat sign centered around (cx, cy), scaled by `s` (1.0 at JIANPU_FONT_SIZE = 22).
fn draw_jianpu_flat(svg: &mut SvgBuilder, cx: f64, cy: f64, s: f64) {
    // Flat is drawn ~30% larger than the sharp so its bowl stays legible at phone sizes.
    let s = s * 1.3;
    let sw = (1.15 * s).max(0.7);
    let stem_x = cx - 1.6 * s;
    let top_y = cy - 6.2 * s;
    let bot_y = cy + 3.4 * s;
    svg.line(stem_x, top_y, stem_x, bot_y, NOTE_COLOR, sw);
    let d = format!(
        "M{:.1},{:.1} C{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
        stem_x,
        cy + 0.1 * s,
        stem_x + 4.4 * s,
        cy - 2.2 * s,
        stem_x + 5.0 * s,
        cy + 1.8 * s,
        stem_x,
        bot_y
    );
    svg.path(&d, "none", NOTE_COLOR, sw);
}

/// Draw a compact SVG natural sign (`♮`) centered around (cx, cy), scaled by `s`.
fn draw_jianpu_natural(svg: &mut SvgBuilder, cx: f64, cy: f64, s: f64) {
    let sw = (0.9 * s).max(0.55);
    let dx = 1.4 * s;
    let bar_h = 1.5 * s;
    let stem_ext = 4.2 * s;
    // Left vertical stem extends upward; right vertical stem extends downward.
    svg.line(cx - dx, cy - stem_ext, cx - dx, cy + bar_h, NOTE_COLOR, sw);
    svg.line(cx + dx, cy - bar_h, cx + dx, cy + stem_ext, NOTE_COLOR, sw);
    // Two slightly slanted crossbars.
    svg.line(cx - dx, cy - bar_h + 0.4 * s, cx + dx, cy - bar_h - 0.4 * s, NOTE_COLOR, sw * 1.25);
    svg.line(cx - dx, cy + bar_h + 0.4 * s, cx + dx, cy + bar_h - 0.4 * s, NOTE_COLOR, sw * 1.25);
}

/// Draw a compact SVG double-sharp sign (`𝄪`) centered around (cx, cy), scaled by `s`.
fn draw_jianpu_double_sharp(svg: &mut SvgBuilder, cx: f64, cy: f64, s: f64) {
    let sw = (0.95 * s).max(0.55);
    let r = 2.6 * s;
    svg.line(cx - r, cy - r, cx + r, cy + r, NOTE_COLOR, sw);
    svg.line(cx - r, cy + r, cx + r, cy - r, NOTE_COLOR, sw);
    let dot_r = (0.9 * s).max(0.5);
    svg.circle(cx - r, cy - r, dot_r, NOTE_COLOR);
    svg.circle(cx + r, cy - r, dot_r, NOTE_COLOR);
    svg.circle(cx - r, cy + r, dot_r, NOTE_COLOR);
    svg.circle(cx + r, cy + r, dot_r, NOTE_COLOR);
}

/// Draw accidental symbol(s) (`^`, `_`, `^^`, `__`, `n`) to the upper-left of a jianpu digit (§6.2.5.3).
fn draw_jianpu_accidental(
    svg: &mut SvgBuilder,
    nx: f64,
    y: f64,
    font_size: f64,
    accidental: Option<&str>,
) {
    let Some(acc) = accidental else { return };
    let s = font_size / JIANPU_FONT_SIZE;
    let cy = y - font_size * 0.30;
    match acc {
        "^" => draw_jianpu_sharp(svg, nx - font_size * 0.38, cy, s),
        "_" => draw_jianpu_flat(svg, nx - font_size * 0.50, cy, s),
        "n" => draw_jianpu_natural(svg, nx - font_size * 0.38, cy, s),
        "^^" => draw_jianpu_double_sharp(svg, nx - font_size * 0.42, cy, s),
        "__" => {
            draw_jianpu_flat(svg, nx - font_size * 0.50, cy, s * 0.85);
            draw_jianpu_flat(svg, nx - font_size * 0.84, cy, s * 0.85);
        }
        _ => {}
    }
}

/// Top Y coordinate of a jianpu digit including any high octave dots above it.
/// Used to position ties, slurs, and tuplet brackets cleanly above high octave dots (§6.3.9.2, §6.3.12.6, §7.10.6).
pub(super) fn jianpu_note_top_y(note_y: f64, octave_dots: i32, font_size: f64) -> f64 {
    let s = font_size / JIANPU_FONT_SIZE;
    if octave_dots > 0 {
        let dot_r = (1.7 * s).max(0.9);
        let dot_step = 4.2 * s;
        note_y - font_size * 0.56 - dot_step * ((octave_dots - 1) as f64) - dot_r
    } else {
        note_y - font_size * 0.50
    }
}

/// Draw one Jianpu note/rest (digit in serif font, accidental, octave dots, and optional duration dot).
/// Underlines are drawn separately as continuous spans across consecutive notes.
#[allow(clippy::too_many_arguments)]
fn draw_jianpu_note(
    svg: &mut SvgBuilder,
    nx: f64,
    y: f64,
    font_size: f64,
    digit: u8,
    octave_dots: i32,
    accidental: Option<&str>,
    underlines: u8,
    suffix_dot: bool,
) {
    let s = font_size / JIANPU_FONT_SIZE;
    draw_jianpu_accidental(svg, nx, y, font_size, accidental);

    let digit_str = if digit == 0 {
        "0".to_string()
    } else {
        ((b'0' + digit) as char).to_string()
    };
    svg.text(
        nx,
        y,
        &digit_str,
        font_size,
        "normal",
        NOTE_COLOR,
        "middle",
        Some("middle"),
    );

    let dot_r = (1.7 * s).max(0.9);
    let dot_step = 4.2 * s;
    // Hug octave dots closely to their own digit so in stacked multi-voice jianpu
    // each dot is unmistakably grouped with its owning numeral.
    for k in 0..octave_dots.max(0) {
        let cy = y - font_size * 0.56 - dot_step * (k as f64);
        svg.circle(nx, cy, dot_r, NOTE_COLOR);
    }

    let underline_base_y = y + font_size * 0.48;
    let underline_step = 3.5 * s;
    let lower_start = if underlines == 0 {
        y + font_size * 0.56
    } else {
        underline_base_y + underline_step * (underlines as f64) + 2.2 * s
    };
    for k in 0..(-octave_dots).max(0) {
        let cy = lower_start + dot_step * (k as f64);
        svg.circle(nx, cy, dot_r, NOTE_COLOR);
    }

    if suffix_dot {
        svg.circle(nx + font_size * 0.44, y + font_size * 0.16, dot_r, NOTE_COLOR);
    }
}

/// Draw one Jianpu duration dash centered at `dash_x`.
fn draw_jianpu_dash(svg: &mut SvgBuilder, dash_x: f64, y: f64, font_size: f64) {
    let s = font_size / JIANPU_FONT_SIZE;
    let half = 5.0 * s;
    svg.line(dash_x - half, y, dash_x + half, y, NOTE_COLOR, (1.8 * s).max(1.0));
}

/// Uniform font size and vertical step for a vertically stacked jianpu chord/polyphony of `count` notes.
/// Keeps numeral size consistent across single notes and chords, matching printed jianpu scores,
/// with enough vertical clearance for per-voice underlines and octave dots.
fn jianpu_chord_layout(count: usize) -> (f64, f64) {
    let step = if count <= 1 {
        0.0
    } else if count <= 3 {
        34.0
    } else {
        28.0
    };
    (JIANPU_FONT_SIZE, step)
}

/// Half-height (above and below staff `center_y`) needed to enclose all stacked voices and
/// same-voice chords on `staff_filter` in a single measure.
/// Returns `13.0` for a single-voice, non-chord measure (matching single-digit height).
pub(super) fn jianpu_measure_stack_half_height(
    measure: &crate::model::Measure,
    staff_filter: i32,
) -> f64 {
    let mut max_chord_by_voice: std::collections::HashMap<i32, usize> =
        std::collections::HashMap::new();
    let mut cur_chord_by_voice: std::collections::HashMap<i32, usize> =
        std::collections::HashMap::new();

    for note in &measure.notes {
        if note.staff.unwrap_or(1) != staff_filter || note.grace {
            continue;
        }
        let v = note.voice.unwrap_or(TOP_VOICE);
        if note.rest || note.pitch.is_none() {
            cur_chord_by_voice.insert(v, 0);
            continue;
        }
        let cur = cur_chord_by_voice.entry(v).or_insert(0);
        if note.chord && *cur > 0 {
            *cur += 1;
        } else {
            *cur = 1;
        }
        let max_c = max_chord_by_voice.entry(v).or_insert(0);
        if *cur > *max_c {
            *max_c = *cur;
        }
    }

    let total_slots: usize = max_chord_by_voice.values().sum();
    if total_slots <= 1 {
        13.0
    } else {
        let (_, step) = jianpu_chord_layout(total_slots);
        ((total_slots - 1) as f64 / 2.0) * step + 13.0
    }
}

/// Maximum vertical half-height across all measures in a system for a given `(part, staff_filter)`.
pub(super) fn jianpu_staff_system_half_height(
    part: &crate::model::Part,
    staff_filter: i32,
    measure_indices: &[usize],
) -> f64 {
    measure_indices
        .iter()
        .filter_map(|&idx| part.measures.get(idx))
        .map(|m| jianpu_measure_stack_half_height(m, staff_filter))
        .fold(13.0_f64, f64::max)
}

/// Compute the beat-group index for an onset `beat` (in quarter notes) at underline `level` (1=8th, 2=16th, 3=32nd)
/// according to GB/T 46845—2025 §6.3.13 (时值组合法) and §5.11.2.3(b):
/// - Simple meters (3/4, 4/4, 2/2, etc.): break underlines at every quarter-note beat (`1.0`).
/// - 2/4 special case (§6.3.13.4b): continuous eighth notes (level 1) may connect across the measure (`2.0`);
///   16ths/32nds (level >= 2) break at each quarter-note beat (`1.0`).
/// - Compound meters (6/8, 9/8, 12/8, §6.3.13.5): group by dotted-quarter beat (`1.5` quarters = 3 eighths).
/// - 3/8: single group of `1.5` quarters.
/// - Mixed meters (§6.3.13.6): 5/8 groups as `3+2` (boundary at `1.5`); 7/8 groups as `2+2+3` (boundaries at `1.0`, `2.0`).
pub(super) fn beat_group_index(
    beat: f64,
    time: Option<&crate::model::TimeSignature>,
    level: u8,
) -> i32 {
    let b = (beat + 1e-4).max(0.0);
    if let Some(t) = time {
        match (t.beats, t.beat_type) {
            (2, 4) => {
                if level == 1 {
                    (b / 2.0).floor() as i32
                } else {
                    b.floor() as i32
                }
            }
            (beats, 8) if beats >= 3 && beats % 3 == 0 => {
                // 3/8, 6/8, 9/8, 12/8: 3 eighths = 1.5 quarter notes per compound beat
                (b / 1.5).floor() as i32
            }
            (5, 8) => {
                // 5/8: 3+2 eighths -> [0..1.5), [1.5..2.5)
                if b < 1.5 { 0 } else { 1 }
            }
            (7, 8) => {
                // 7/8: 2+2+3 eighths -> [0..1.0), [1.0..2.0), [2.0..3.5)
                if b < 1.0 { 0 } else if b < 2.0 { 1 } else { 2 }
            }
            _ => b.floor() as i32,
        }
    } else {
        b.floor() as i32
    }
}

/// Draw continuous underline spans (1 = eighth, 2 = sixteenth, 3 = 32nd) across consecutive notes
/// within the same beat group per GB/T 46845—2025 §6.3.13 & §5.11.2.3(b).
/// Each item is `(x, underlines, bottom_y, beat)` where `bottom_y` is just under the lowest digit at `x`.
fn draw_jianpu_underlines(
    svg: &mut SvgBuilder,
    items: &[(f64, u8, f64, f64)],
    font_size: f64,
    time: Option<&crate::model::TimeSignature>,
) {
    let s = font_size / JIANPU_FONT_SIZE;
    let pad = 6.5 * s;
    let step = 3.5 * s;
    let sw = (1.5 * s).max(0.8);

    let flush_run = |svg: &mut SvgBuilder, start: usize, end: usize, level: u8| {
        let x1 = items[start].0 - pad;
        let x2 = items[end].0 + pad;
        let base_y = items[start..=end]
            .iter()
            .map(|it| it.2)
            .fold(f64::NEG_INFINITY, f64::max);
        let ly = base_y + step * ((level - 1) as f64);
        svg.line(x1, ly, x2, ly, NOTE_COLOR, sw);
    };

    for level in 1u8..=3u8 {
        let mut run_start: Option<usize> = None;
        for i in 0..items.len() {
            let on = items[i].1 >= level;
            if on {
                if let Some(start) = run_start {
                    let prev_group = beat_group_index(items[i - 1].3, time, level);
                    let cur_group = beat_group_index(items[i].3, time, level);
                    if cur_group != prev_group {
                        flush_run(svg, start, i - 1, level);
                        run_start = Some(i);
                    }
                } else {
                    run_start = Some(i);
                }
            } else if let Some(start) = run_start {
                flush_run(svg, start, i - 1, level);
                run_start = None;
            }
        }
        if let Some(start) = run_start {
            flush_run(svg, start, items.len() - 1, level);
        }
    }
}

/// Key label text e.g. "1 = C", "1 = Am". Same as sample key_label_text.
fn key_label_text(key_fifths: i32, key_mode: Option<&str>) -> String {
    fn pitch_class_to_name(pc: i32) -> &'static str {
        match pc.rem_euclid(12) {
            0 => "C", 1 => "C#", 2 => "D", 3 => "Eb", 4 => "E", 5 => "F",
            6 => "F#", 7 => "G", 8 => "Ab", 9 => "A", 10 => "Bb", 11 => "B",
            _ => "?",
        }
    }
    let tonic = key_root_semitone(key_fifths);
    let mode_suffix = match key_mode.map(|s| s.to_lowercase()).as_deref() {
        Some("minor") => "m",
        Some("dorian") => " (Dorian)",
        Some("mixolydian") => " (Mixolydian)",
        _ => "",
    };
    format!("1 = {}{}", pitch_class_to_name(tonic), mode_suffix)
}

/// Whether jianpu shows the `1 = X` key label (GB/T 46845—2025 §6.2.9.2).
///
/// Shown only for untransposed scores. On a transposed score the digits are
/// relative to the concert key and the sharps/flats/octave dots carry the
/// transposition, so a fixed `1 = X` would contradict the notation.
pub(super) fn show_key_label(score: &Score) -> bool {
    score.transposed_by == 0
}

/// Draw the jianpu key label (e.g. "1 = C", "1 = Am") at (x, y). Used for measure 0 and mid-score key changes.
pub(super) fn render_key_label(
    svg: &mut SvgBuilder,
    x: f64,
    y: f64,
    key_fifths: i32,
    key_mode: Option<&str>,
) {
    let label = key_label_text(key_fifths, key_mode);
    svg.text(x, y, &label, JIANPU_KEY_LABEL_FONT, "normal", NOTE_COLOR, "start", None);
}

/// Per-voice vertical lane layout on a single jianpu staff within a measure.
///
/// Each active pitched voice gets a dedicated vertical band sized to its maximum
/// simultaneous same-voice chord count in the measure, ordered top-to-bottom by
/// ascending voice number (e.g. Soprano voice 1 above Alto voice 2).
struct JianpuVoiceLayout {
    voice_center_y: std::collections::HashMap<i32, f64>,
    voice_count: usize,
    step: f64,
}

/// Compute per-voice vertical bands for all pitched notes on `staff_filter` in `measure`.
///
/// - Single voice with chords: 1 band centered at `center_y`; single notes sit at `center_y`
///   and same-voice chords stack vertically around `center_y` (highest MIDI pitch on top).
/// - Multiple voices (e.g. SATB): each voice stays on its own horizontal row across the whole
///   measure even on beats where only one voice has a new note onset, so single-voice notes
///   never jump to the vertical center and each voice's duration dashes stay on its own row.
/// - Multi-voice with same-voice chords: each voice's chord notes stack within that voice's
///   own vertical band without overlapping other voices.
fn compute_jianpu_voice_layout(
    measure: &crate::model::Measure,
    staff_filter: i32,
    note_positions: &[f64],
    center_y: f64,
) -> JianpuVoiceLayout {
    const X_EPS: f64 = 0.5;
    let mut max_chord_by_voice: std::collections::BTreeMap<i32, usize> =
        std::collections::BTreeMap::new();

    for i in 0..measure.notes.len().min(note_positions.len()) {
        let note = &measure.notes[i];
        if note.staff.unwrap_or(1) != staff_filter || note.grace || note.rest || note.pitch.is_none() {
            continue;
        }
        let nx = note_positions[i];
        // Process each X-group once at its first pitched note index.
        let is_first = (0..i).all(|k| {
            let other = &measure.notes[k];
            other.staff.unwrap_or(1) != staff_filter
                || other.grace
                || other.rest
                || other.pitch.is_none()
                || (note_positions[k] - nx).abs() > X_EPS
        });
        if !is_first {
            continue;
        }
        let mut counts_at_x: std::collections::HashMap<i32, usize> =
            std::collections::HashMap::new();
        for k in i..measure.notes.len().min(note_positions.len()) {
            let other = &measure.notes[k];
            if other.staff.unwrap_or(1) == staff_filter
                && !other.grace
                && !other.rest
                && other.pitch.is_some()
                && (note_positions[k] - nx).abs() <= X_EPS
            {
                *counts_at_x.entry(other.voice.unwrap_or(TOP_VOICE)).or_insert(0) += 1;
            }
        }
        for (v, cnt) in counts_at_x {
            let entry = max_chord_by_voice.entry(v).or_insert(0);
            if cnt > *entry {
                *entry = cnt;
            }
        }
    }

    let voice_count = max_chord_by_voice.len();
    let mut voice_center_y = std::collections::HashMap::new();
    if voice_count == 0 {
        return JianpuVoiceLayout {
            voice_center_y,
            voice_count: 0,
            step: 0.0,
        };
    }
    if voice_count == 1 {
        let (&v, _) = max_chord_by_voice.iter().next().unwrap();
        voice_center_y.insert(v, center_y);
        return JianpuVoiceLayout {
            voice_center_y,
            voice_count: 1,
            step: 0.0,
        };
    }

    let total_slots: usize = max_chord_by_voice.values().sum();
    let (_, step) = jianpu_chord_layout(total_slots);
    let mut slot_cursor = 0usize;
    for (&v, &max_c) in &max_chord_by_voice {
        let band_center_slot = slot_cursor as f64 + (max_c as f64 - 1.0) / 2.0;
        let band_y = center_y + (band_center_slot - (total_slots as f64 - 1.0) / 2.0) * step;
        voice_center_y.insert(v, band_y);
        slot_cursor += max_c;
    }

    JianpuVoiceLayout {
        voice_center_y,
        voice_count,
        step,
    }
}

/// Compute `(note_index, y)` for all pitched notes in an X-group using `voice_layout`.
/// Notes within each voice are sorted highest MIDI pitch first so same-voice chords stack top-to-bottom.
fn jianpu_group_note_ys(
    measure: &crate::model::Measure,
    group_indices: &[usize],
    voice_layout: &JianpuVoiceLayout,
    center_y: f64,
) -> Vec<(usize, i32, f64, bool)> {
    // Group pitched notes by voice (ascending voice order).
    let mut by_voice: std::collections::BTreeMap<i32, Vec<(usize, i32)>> =
        std::collections::BTreeMap::new();
    for &k in group_indices {
        let n = &measure.notes[k];
        if !n.rest {
            if let Some(ref p) = n.pitch {
                by_voice
                    .entry(n.voice.unwrap_or(TOP_VOICE))
                    .or_default()
                    .push((k, p.to_midi()));
            }
        }
    }

    let mut result = Vec::new();
    for (voice, mut notes) in by_voice {
        notes.sort_by_key(|&(_, midi)| std::cmp::Reverse(midi));
        let count = notes.len();
        let v_center = voice_layout
            .voice_center_y
            .get(&voice)
            .copied()
            .unwrap_or(center_y);
        let step = if voice_layout.voice_count <= 1 {
            jianpu_chord_layout(count).1
        } else {
            voice_layout.step
        };
        for (idx, (k, _)) in notes.into_iter().enumerate() {
            let ny = v_center + (idx as f64 - (count - 1) as f64 / 2.0) * step;
            let is_voice_bottom = idx + 1 == count;
            result.push((k, voice, ny, is_voice_bottom));
        }
    }
    result
}

/// Y position for each note on this staff for tie/slur/lyric rendering (accounts for per-voice lanes and chord stacking).
pub(super) fn jianpu_note_y_positions_for_ties(
    measure: &crate::model::Measure,
    staff_filter: i32,
    note_positions: &[f64],
    staff_y: f64,
) -> Vec<f64> {
    let center_y = staff_y + STAFF_HEIGHT / 2.0;
    let mut ys = vec![center_y; measure.notes.len()];
    let voice_layout = compute_jianpu_voice_layout(measure, staff_filter, note_positions, center_y);
    const X_EPS: f64 = 0.5;
    let mut i = 0;
    while i < measure.notes.len() {
        let note = &measure.notes[i];
        if note.staff.unwrap_or(1) != staff_filter {
            i += 1;
            continue;
        }
        if i >= note_positions.len() {
            break;
        }
        let nx = note_positions[i];
        let group_indices: Vec<usize> = (0..measure.notes.len())
            .filter(|&k| measure.notes[k].staff.unwrap_or(1) == staff_filter && !measure.notes[k].grace)
            .filter(|&k| k < note_positions.len() && (note_positions[k] - nx).abs() <= X_EPS)
            .collect();
        if group_indices.iter().min().copied() != Some(i) {
            i += 1;
            continue;
        }
        for (k, _, ny, _) in jianpu_group_note_ys(measure, &group_indices, &voice_layout, center_y) {
            ys[k] = ny;
        }
        i += 1;
    }
    ys
}

/// Top Y position (above digit and any high octave dots) for each note on this staff,
/// used by ties, slurs, and tuplets so curves and brackets never collide with high octave dots.
pub(super) fn jianpu_note_top_ys(
    measure: &crate::model::Measure,
    staff_filter: i32,
    note_y_positions: &[f64],
    key_fifths_for_degree: i32,
    key_mode: Option<&str>,
) -> Vec<f64> {
    measure
        .notes
        .iter()
        .enumerate()
        .map(|(i, note)| {
            let ny = note_y_positions.get(i).copied().unwrap_or(0.0);
            if note.staff.unwrap_or(1) != staff_filter || note.rest {
                return jianpu_note_top_y(ny, 0, JIANPU_FONT_SIZE);
            }
            let octave_dots = note
                .pitch
                .as_ref()
                .map(|p| pitch_to_jianpu_parts(p, key_fifths_for_degree, key_mode).1)
                .unwrap_or(0);
            jianpu_note_top_y(ny, octave_dots, JIANPU_FONT_SIZE)
        })
        .collect()
}

/// Render one measure of Jianpu: key label (first measure), then one `<text>` per note/rest (same pattern as lyrics).
/// Uses the same `note_positions` and same index `i` as lyrics; we center every note head at nx using a single
/// note-head width (excluding duration suffix), so lyrics centered at nx align with the note.
/// When a note has duration dashes (half=1, half-dotted=2, whole=3), the digit is drawn at the note position
/// and each dash is drawn at its own beat column in `beat_x_map` so dashes align vertically across parts
/// and receive the same beat spacing as quarter notes.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_jianpu_measure(
    svg: &mut SvgBuilder,
    measure: &crate::model::Measure,
    staff_y: f64,
    staff_filter: i32,
    key_fifths: i32,
    key_fifths_for_degree: i32,
    key_mode: Option<&str>,
    time: Option<&crate::model::TimeSignature>,
    divisions: i32,
    note_positions: &[f64],
    beat_x_map: &[(f64, f64)],
    measure_x: f64,
    measure_width: f64,
    left_inset: f64,
    right_inset: f64,
    draw_key_label: bool,
) {
    let jianpu_center_y = staff_y + STAFF_HEIGHT / 2.0;
    let div = divisions.max(1) as f64;

    let left_x = measure_x + left_inset;
    let usable_width = (measure_width - left_inset - right_inset).max(0.0);

    let tuplet_groups = find_tuplet_groups(measure, Some(staff_filter));

    // Key label: when draw_key_label is true, draw "1 = C" etc. at measure start.
    // The single call site (mod.rs) always passes false and draws key/time at the bar instead.
    if draw_key_label {
        let label = key_label_text(key_fifths, key_mode);
        let label_x = measure_x;
        let label_y = jianpu_center_y - 20.0;
        svg.text(
            label_x,
            label_y,
            &label,
            JIANPU_KEY_LABEL_FONT,
            "normal",
            NOTE_COLOR,
            "start",
            None,
        );
    }

    // Beat onsets (in quarters) for all notes in this measure, used for beat-accurate dash
    // placement via the shared `beat_x_map` and to suppress redundant secondary-voice rests
    // during sustaining pitched notes.
    let note_beats = super::beat_map::compute_note_beat_times(&measure.notes, divisions);

    // Fallback total beats in case beat_x_map is empty.
    let measure_total_beats: f64 = measure
        .notes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.staff.unwrap_or(1) == staff_filter && !n.grace)
        .map(|(k, n)| note_beats.get(k).copied().unwrap_or(0.0) + n.duration as f64 / div)
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let dash_x_for_beat = |beat: f64, note_x: f64| -> f64 {
        let raw = if !beat_x_map.is_empty() {
            super::beat_map::lookup_beat_x(beat_x_map, beat)
        } else {
            left_x + (beat / measure_total_beats) * usable_width
        };
        let max_x = (measure_x + measure_width - 10.0).max(note_x + 10.0);
        raw.max(note_x + 12.0).min(max_x)
    };

    // Compute consistent per-voice vertical lanes across this measure so multi-voice parts
    // (e.g. Soprano + Alto) stay on separate rows even when only one voice attacks on a beat,
    // while same-voice chords still stack vertically within their voice's band.
    let voice_layout =
        compute_jianpu_voice_layout(measure, staff_filter, note_positions, jianpu_center_y);

    // Render each note/chord/rest as SVG marks + serif digit; collect underline spans per voice
    // so stacked polyphonic voices (e.g. Soprano + Alto on one staff) each get their own duration
    // underlines rather than only underlining the bottommost voice.
    // Track measure-scoped accidentals per `(voice, degree, octave_dots)` per GB/T 46845—2025 §6.2.5.4:
    // accidentals apply to subsequent same-octave notes in the same measure and cancel with `♮`.
    const X_EPS: f64 = 0.5;
    let mut underline_items_by_voice: std::collections::BTreeMap<i32, Vec<(f64, u8, f64, f64)>> =
        std::collections::BTreeMap::new();
    let mut active_accidental: std::collections::HashMap<(i32, u8, i32), i8> =
        std::collections::HashMap::new();
    let mut i = 0;
    while i < measure.notes.len() {
        let note = &measure.notes[i];
        if note.staff.unwrap_or(1) != staff_filter {
            i += 1;
            continue;
        }
        if i >= note_positions.len() {
            break;
        }
        let nx = note_positions[i];

        let group_indices: Vec<usize> = (0..measure.notes.len())
            .filter(|&k| measure.notes[k].staff.unwrap_or(1) == staff_filter)
            .filter(|&k| {
                k < note_positions.len() && (note_positions[k] - nx).abs() <= X_EPS
            })
            .collect();

        // Keep all notes on this staff at this X position (all voices and chord notes).
        // Process each X-group once at its lowest note index, advancing by 1 so non-contiguous
        // multi-voice groups (separated by <backup>) never skip intermediate notes.
        if group_indices.iter().min().copied() != Some(i) {
            i += 1;
            continue;
        }

        let (grace_indices, main_indices): (Vec<usize>, Vec<usize>) = group_indices
            .iter()
            .copied()
            .partition(|&k| measure.notes[k].grace);

        let positioned_notes =
            jianpu_group_note_ys(measure, &main_indices, &voice_layout, jianpu_center_y);

        if !grace_indices.is_empty() {
            // Render leading grace note(s) (`倚音`) per GB/T 46845—2025 §7.5.2.1:
            // small 16th note(s) (2 underlines) at the upper-left of the principal note,
            // with an elbow-curved slur line from beneath the underlines to the principal note.
            let principal_y = positioned_notes
                .first()
                .map(|&(_, _, ny, _)| ny)
                .unwrap_or(jianpu_center_y);
            let grace_y = principal_y - JIANPU_FONT_SIZE * 0.42 - JIANPU_GRACE_MAIN_GAP;
            let grace_count = grace_indices.len();
            let grace_step = 8.5;
            let grace_right_x = nx - 11.5;
            let mut grace_underlines_vec: Vec<(f64, u8, f64, f64)> = Vec::new();
            for (g_idx, &k) in grace_indices.iter().enumerate() {
                let grace_note = &measure.notes[k];
                if let Some(ref pitch) = grace_note.pitch {
                    let gx = grace_right_x - ((grace_count - 1 - g_idx) as f64) * grace_step;
                    let (digit, octave_dots, accidental) =
                        pitch_to_jianpu(pitch, key_fifths_for_degree, key_mode);
                    draw_jianpu_note(
                        svg,
                        gx,
                        grace_y,
                        JIANPU_GRACE_FONT_SIZE,
                        digit,
                        octave_dots,
                        accidental,
                        2,
                        false,
                    );
                    grace_underlines_vec.push((
                        gx,
                        2,
                        grace_y + JIANPU_GRACE_FONT_SIZE * 0.48,
                        0.0,
                    ));
                }
            }
            if !grace_underlines_vec.is_empty() {
                draw_jianpu_underlines(svg, &grace_underlines_vec, JIANPU_GRACE_FONT_SIZE, None);
                // Elbow-curved slur from beneath center of grace underlines toward principal note.
                let mid_gx = (grace_underlines_vec.first().unwrap().0
                    + grace_underlines_vec.last().unwrap().0)
                    / 2.0;
                let s = JIANPU_GRACE_FONT_SIZE / JIANPU_FONT_SIZE;
                let start_y = grace_y + JIANPU_GRACE_FONT_SIZE * 0.48 + 3.5 * s + 1.5;
                let end_x = nx - 5.0;
                let end_y = principal_y - 3.0;
                let elbow_d = format!(
                    "M{:.1},{:.1} Q{:.1},{:.1} {:.1},{:.1}",
                    mid_gx,
                    start_y,
                    mid_gx,
                    end_y + 1.5,
                    end_x,
                    end_y
                );
                svg.path(&elbow_d, "none", NOTE_COLOR, 0.9);
            }
            if main_indices.is_empty() {
                i += 1;
                continue;
            }
        }

        // Draw pitched notes on their voice lanes (with same-voice chords stacked within the band).
        let font_size = JIANPU_FONT_SIZE;
        for (note_idx, voice, ny, is_voice_bottom) in &positioned_notes {
            let pn = &measure.notes[*note_idx];
            let pn_dur_q = pn.duration as f64 / div;
            let (pn_underlines, pn_dot, pn_dashes) =
                duration_to_jianpu_for_note(pn_dur_q, pn.dot, pn.note_type.as_deref());
            let pn_beat = note_beats.get(*note_idx).copied().unwrap_or(0.0);
            if let Some(ref pitch) = pn.pitch {
                let (digit, octave_dots, offset) =
                    pitch_to_jianpu_parts(pitch, key_fifths_for_degree, key_mode);
                let acc_key = (*voice, digit, octave_dots);
                let prev_offset = active_accidental.get(&acc_key).copied();
                let accidental: Option<&str> = if pn.tie_stop && prev_offset.is_none() {
                    // Tied across a barline (§6.2.5.4c): accidental carries over without re-notating,
                    // and if the same pitch recurs after the tie ends (§6.2.5.4e) it will be re-notated.
                    None
                } else {
                    let prev = prev_offset.unwrap_or(0);
                    if offset != prev {
                        active_accidental.insert(acc_key, offset);
                        if offset == 0 {
                            Some("n")
                        } else {
                            let sym = accidental_symbol(offset);
                            if sym.is_empty() { None } else { Some(sym) }
                        }
                    } else {
                        None
                    }
                };
                let note_underlines = if *is_voice_bottom { pn_underlines } else { 0 };
                draw_jianpu_note(svg, nx, *ny, font_size, digit, octave_dots, accidental, note_underlines, pn_dot);
            }
            if *is_voice_bottom {
                underline_items_by_voice
                    .entry(*voice)
                    .or_default()
                    .push((nx, pn_underlines, *ny + font_size * 0.48, pn_beat));
            }
            for k in 0..pn_dashes {
                let dash_x = dash_x_for_beat(pn_beat + 1.0 + k as f64, nx);
                draw_jianpu_dash(svg, dash_x, *ny, font_size);
            }
        }

        // Draw rests on each active voice's own lane per GB/T 46845—2025 §6.3.7.2 & §6.3.8.5–6:
        // Rests NEVER use dashes (`-`); rests longer than a quarter repeat `0` (`0 0`, `0 0 0`, `0 0 0 0`).
        // Rest-only secondary voices (not present in `voice_layout`) are suppressed when another
        // voice on this staff is already sustaining a pitched note across this beat.
        let rest_indices: Vec<usize> = main_indices
            .iter()
            .copied()
            .filter(|&k| measure.notes[k].rest)
            .collect();
        if !rest_indices.is_empty() {
            if voice_layout.voice_count == 0 {
                // All-rest measure on this staff: draw a single centered rest.
                let lead_idx = rest_indices[0];
                let lead_rest = &measure.notes[lead_idx];
                let duration_quarters = lead_rest.duration as f64 / div;
                let (underlines, dot, extra_zeros) =
                    rest_to_jianpu(duration_quarters, lead_rest.dot, lead_rest.note_type.as_deref());
                let rest_beat = note_beats.get(lead_idx).copied().unwrap_or(0.0);
                draw_jianpu_note(svg, nx, jianpu_center_y, font_size, 0, 0, None, underlines, dot);
                underline_items_by_voice
                    .entry(lead_rest.voice.unwrap_or(TOP_VOICE))
                    .or_default()
                    .push((nx, underlines, jianpu_center_y + font_size * 0.48, rest_beat));
                for k in 0..extra_zeros {
                    let zero_x = dash_x_for_beat(rest_beat + 1.0 + k as f64, nx);
                    draw_jianpu_note(svg, zero_x, jianpu_center_y, font_size, 0, 0, None, 0, false);
                }
            } else {
                let mut seen_rest_voices: std::collections::HashSet<i32> =
                    std::collections::HashSet::new();
                for rest_idx in rest_indices {
                    let rest_note = &measure.notes[rest_idx];
                    let voice = rest_note.voice.unwrap_or(TOP_VOICE);
                    if !seen_rest_voices.insert(voice) {
                        continue;
                    }
                    let rest_beat = note_beats.get(rest_idx).copied().unwrap_or(0.0);
                    let ny = if let Some(&lane_y) = voice_layout.voice_center_y.get(&voice) {
                        lane_y
                    } else {
                        let covered_by_sounding = measure.notes.iter().enumerate().any(|(k, other)| {
                            if other.rest || other.grace || other.staff.unwrap_or(1) != staff_filter {
                                return false;
                            }
                            let other_start = note_beats.get(k).copied().unwrap_or(0.0);
                            let other_end = other_start + other.duration as f64 / div;
                            other_start <= rest_beat + 1e-4 && rest_beat < other_end - 1e-4
                        });
                        if covered_by_sounding {
                            continue;
                        }
                        jianpu_center_y
                    };
                    let duration_quarters = rest_note.duration as f64 / div;
                    let (underlines, dot, extra_zeros) =
                        rest_to_jianpu(duration_quarters, rest_note.dot, rest_note.note_type.as_deref());
                    draw_jianpu_note(svg, nx, ny, font_size, 0, 0, None, underlines, dot);
                    underline_items_by_voice
                        .entry(voice)
                        .or_default()
                        .push((nx, underlines, ny + font_size * 0.48, rest_beat));
                    for k in 0..extra_zeros {
                        let zero_x = dash_x_for_beat(rest_beat + 1.0 + k as f64, nx);
                        draw_jianpu_note(svg, zero_x, ny, font_size, 0, 0, None, 0, false);
                    }
                }
            }
        }

        // If this group is the start of a tuplet, draw a split bracket above the notes and any
        // high octave dots with an italic Arabic numeral centered in the opening (§6.3.12.2, §6.3.12.6).
        let first_in_group = group_indices.iter().min().copied().unwrap_or(i);
        if let Some((tuplet_indices, actual_notes)) = tuplet_groups.iter().find(|(indices, _)| !indices.is_empty() && indices[0] == first_in_group) {
            let last_idx = *tuplet_indices.last().unwrap_or(&first_in_group);
            if last_idx < note_positions.len() {
                let x_first = note_positions[first_in_group];
                let x_last = note_positions[last_idx];
                let center_x = (x_first + x_last) / 2.0;
                const JIANPU_TUPLET_FONT: f64 = 11.0;
                const JIANPU_TUPLET_BRACKET_PAD: f64 = 5.0;
                const JIANPU_TUPLET_BRACKET_HOOK: f64 = 5.0;
                // Place bracket cleanly above the highest note + high octave dots in the tuplet group.
                let min_top_y = tuplet_indices
                    .iter()
                    .map(|&t_idx| {
                        let tn = &measure.notes[t_idx];
                        let t_voice = tn.voice.unwrap_or(TOP_VOICE);
                        let lane_y = voice_layout
                            .voice_center_y
                            .get(&t_voice)
                            .copied()
                            .unwrap_or(jianpu_center_y);
                        let oct_dots = tn
                            .pitch
                            .as_ref()
                            .map(|p| pitch_to_jianpu_parts(p, key_fifths_for_degree, key_mode).1)
                            .unwrap_or(0);
                        jianpu_note_top_y(lane_y, oct_dots, JIANPU_FONT_SIZE)
                    })
                    .fold(f64::INFINITY, f64::min);
                let bracket_y = if min_top_y.is_finite() {
                    min_top_y - 9.0
                } else {
                    jianpu_center_y - 26.0
                };
                let x_left = x_first - JIANPU_TUPLET_BRACKET_PAD;
                let x_right = x_last + JIANPU_TUPLET_BRACKET_PAD;
                let num_str = actual_notes.to_string();
                let gap_half = (num_str.len() as f64 * 4.5 + 3.0).min((x_right - x_left) * 0.35);
                if center_x - gap_half > x_left {
                    svg.line(x_left, bracket_y, center_x - gap_half, bracket_y, NOTE_COLOR, 1.0);
                }
                if center_x + gap_half < x_right {
                    svg.line(center_x + gap_half, bracket_y, x_right, bracket_y, NOTE_COLOR, 1.0);
                }
                svg.line(x_left, bracket_y, x_left, bracket_y + JIANPU_TUPLET_BRACKET_HOOK, NOTE_COLOR, 1.0);
                svg.line(x_right, bracket_y, x_right, bracket_y + JIANPU_TUPLET_BRACKET_HOOK, NOTE_COLOR, 1.0);
                svg.styled_text(
                    center_x,
                    bracket_y,
                    &num_str,
                    JIANPU_TUPLET_FONT,
                    "normal",
                    NOTE_COLOR,
                    "middle",
                    None,
                    Some("italic"),
                    Some("middle"),
                );
            }
        }

        i += 1;
    }

    for items in underline_items_by_voice.values() {
        draw_jianpu_underlines(svg, items, JIANPU_FONT_SIZE, time);
    }
}
