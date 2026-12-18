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

use crate::model::Pitch;
use super::constants::*;
use super::svg_builder::SvgBuilder;
use super::tuplet::find_tuplet_groups;

/// Default fallback voice number for melody (top layer) in single-staff / voice-1 scores.
const TOP_VOICE: i32 = 1;

/// Determine the primary (melody/top-layer) voice for a given staff in a measure.
/// MusicXML commonly assigns voices 1–4 to staff 1, 5–8 to staff 2, etc.
/// Prefer `(staff - 1) * 4 + 1` when present on this staff; otherwise fall back to the
/// lowest voice number present on this staff (or `TOP_VOICE` if empty).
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
        11 => (7, Some("_")), // leading tone
        _ => (1, None),
    }
}

/// Convert pitch and key to Jianpu digit (1–7), octave dots, and accidental string.
/// Uses mode-aware scale degree when key_mode is provided; otherwise major-only.
pub(super) fn pitch_to_jianpu(
    pitch: &Pitch,
    key_fifths: i32,
    key_mode: Option<&str>,
) -> (u8, i32, Option<&'static str>) {
    let midi = pitch.to_midi();
    let pitch_class = (midi.rem_euclid(12)) as u8;
    let root = key_root_semitone(key_fifths);

    let (degree, accidental_str) = if key_mode.is_some() {
        let scale = build_scale(root, key_mode);
        let (degree_index, offset) = find_scale_degree(pitch_class, &scale);
        let acc = accidental_symbol(offset);
        let degree = (degree_index + 1) as u8;
        let acc_opt = if acc.is_empty() { None } else { Some(acc) };
        (degree, acc_opt)
    } else {
        let semi = (pitch_class as i32 - root).rem_euclid(12);
        let (d, acc) = semitone_to_degree_acc(semi);
        (d, acc)
    };

    let octave_rel = (midi / 12) - 5;
    let octave_dots = octave_rel.clamp(-2, 2);

    (degree, octave_dots, accidental_str)
}

/// Epsilon for duration comparison (avoids floating point noise).
const DURATION_EPS: f64 = 0.01;

/// Duration in quarter notes to underline count (0–3). Same as sample: eighth=1, sixteenth=2, 32nd=3.
fn duration_to_underline_count(duration_quarters: f64) -> u8 {
    let duration = duration_quarters.max(0.0);
    let eighth = 0.5;
    let sixteenth = 0.25;
    let thirty_second = 0.125;
    if (duration - eighth).abs() < DURATION_EPS {
        1
    } else if duration <= sixteenth + DURATION_EPS {
        if duration <= thirty_second + DURATION_EPS {
            3
        } else {
            2
        }
    } else {
        0
    }
}

/// Duration in quarter notes to Jianpu duration style: underlines (0–3), suffix dot, suffix dashes.
/// Half = 1 dash (note + dash), half dotted = 2 dashes (note + dash + dash), whole = 3 dashes (note + dash + dash + dash).
/// When using dashes (half or longer), we render as 1/4 note + dashes only — no dot in the font string.
pub(super) fn duration_to_jianpu(
    duration_quarters: f64,
    dot: bool,
) -> (u8, bool, u8) {
    let underlines = duration_to_underline_count(duration_quarters);
    let suffix_dashes = if duration_quarters >= 3.99 {
        3 // whole: one 1/4 note + three dashes
    } else if duration_quarters >= 2.99 || (dot && duration_quarters >= 1.99) {
        2 // 3 beats (dotted half or 3/4 full-measure rest): one 1/4 note + two dashes
    } else if duration_quarters >= 1.99 {
        1 // half: one 1/4 note + one dash
    } else {
        0
    };
    // Half / half dotted / whole render as 1/4 + dashes only; no dot after the digit.
    let suffix_dot = if suffix_dashes > 0 { false } else { dot };
    (underlines, suffix_dot, suffix_dashes)
}

/// Slot count for width estimation and even spacing: whole = 4, half dotted = 3, half = 2,
/// quarter or any duration smaller than quarter = 1. Used so measure width and note positions
/// follow a single rule.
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
/// Used so measure width estimate reserves space and the last note's dash stays inside the measure bar.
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

/// Draw accidental symbol(s) (`^`, `_`, `^^`, `__`) to the upper-left of a jianpu digit.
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
        "^^" => {
            draw_jianpu_sharp(svg, nx - font_size * 0.38, cy, s * 0.85);
            draw_jianpu_sharp(svg, nx - font_size * 0.62, cy, s * 0.85);
        }
        "__" => {
            draw_jianpu_flat(svg, nx - font_size * 0.50, cy, s * 0.85);
            draw_jianpu_flat(svg, nx - font_size * 0.84, cy, s * 0.85);
        }
        _ => {}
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

/// Draw continuous underline spans (1 = eighth, 2 = sixteenth, 3 = 32nd) across consecutive notes.
/// Each item is `(x, underlines, bottom_y)` where `bottom_y` is the baseline just under the lowest digit at `x`.
fn draw_jianpu_underlines(svg: &mut SvgBuilder, items: &[(f64, u8, f64)], font_size: f64) {
    let s = font_size / JIANPU_FONT_SIZE;
    let pad = 6.5 * s;
    let step = 3.5 * s;
    let sw = (1.5 * s).max(0.8);

    for level in 1u8..=3u8 {
        let mut run_start: Option<usize> = None;
        for i in 0..=items.len() {
            let on = i < items.len() && items[i].1 >= level;
            if on && run_start.is_none() {
                run_start = Some(i);
            } else if !on {
                if let Some(start) = run_start {
                    let x1 = items[start].0 - pad;
                    let x2 = items[i - 1].0 + pad;
                    let base_y = items[start..i]
                        .iter()
                        .map(|it| it.2)
                        .fold(f64::NEG_INFINITY, f64::max);
                    let ly = base_y + step * ((level - 1) as f64);
                    svg.line(x1, ly, x2, ly, NOTE_COLOR, sw);
                    run_start = None;
                }
            }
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

/// Y position for each note on this staff for tie rendering (accounts for chord stacking).
pub(super) fn jianpu_note_y_positions_for_ties(
    measure: &crate::model::Measure,
    staff_filter: i32,
    note_positions: &[f64],
    staff_y: f64,
) -> Vec<f64> {
    let center_y = staff_y + STAFF_HEIGHT / 2.0;
    let mut ys = vec![center_y; measure.notes.len()];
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
        // Stack simultaneous notes vertically (highest MIDI pitch on top, lowest on bottom).
        let mut pitched: Vec<(usize, i32)> = group_indices
            .iter()
            .filter_map(|&k| measure.notes[k].pitch.as_ref().map(|p| (k, p.to_midi())))
            .collect();
        pitched.sort_by_key(|&(_, midi)| std::cmp::Reverse(midi));
        let count = pitched.len();
        if count <= 1 {
            for &k in &group_indices {
                ys[k] = center_y;
            }
        } else {
            let (_, step) = jianpu_chord_layout(count);
            for (idx, &(k, _)) in pitched.iter().enumerate() {
                ys[k] = center_y + (idx as f64 - (count - 1) as f64 / 2.0) * step;
            }
        }
        i += 1;
    }
    ys
}

/// Render one measure of Jianpu: key label (first measure), then one `<text>` per note/rest (same pattern as lyrics).
/// Uses the same `note_positions` and same index `i` as lyrics; we center every note head at nx using a single
/// note-head width (excluding duration suffix), so lyrics centered at nx align with the note.
/// When a note has duration dashes (half=1, half-dotted=2, whole=3), the digit is drawn at the note position
/// and each dash is drawn at its own slot position so even spacing matches the slot grid.
pub(super) fn render_jianpu_measure(
    svg: &mut SvgBuilder,
    measure: &crate::model::Measure,
    staff_y: f64,
    staff_filter: i32,
    key_fifths: i32,
    key_fifths_for_degree: i32,
    key_mode: Option<&str>,
    divisions: i32,
    note_positions: &[f64],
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
    let primary_voice = primary_voice_for_staff(measure, staff_filter);

    // Top layer only: count slots from primary-voice principals as a minimum beat span.
    let total_slots: f64 = measure
        .notes
        .iter()
        .filter(|n| {
            n.staff.unwrap_or(1) == staff_filter
                && n.voice.unwrap_or(TOP_VOICE) == primary_voice
                && !n.grace
                && !n.chord
        })
        .map(|n| slot_count_for_duration(n.duration as f64 / div))
        .sum();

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
    // placement (preventing secondary-voice dashes from spilling across the right barline)
    // and to suppress redundant secondary-voice rests during sustaining pitched notes.
    let note_beats = super::beat_map::compute_note_beat_times(&measure.notes, divisions);

    // Total beats in this measure (from the latest note end on this staff, or primary-voice slots).
    let measure_total_beats: f64 = measure
        .notes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.staff.unwrap_or(1) == staff_filter && !n.grace)
        .map(|(k, n)| note_beats.get(k).copied().unwrap_or(0.0) + n.duration as f64 / div)
        .fold(0.0_f64, f64::max)
        .max(total_slots)
        .max(1.0);
    let dash_x_for_beat = |beat: f64, note_x: f64| -> f64 {
        let raw = left_x + (beat / measure_total_beats) * usable_width;
        let max_x = (measure_x + measure_width - 10.0).max(note_x + 10.0);
        raw.max(note_x + 12.0).min(max_x)
    };

    // Render each note/chord/rest as SVG marks + serif digit; collect underline spans per voice
    // so stacked polyphonic voices (e.g. Soprano + Alto on one staff) each get their own duration
    // underlines rather than only underlining the bottommost voice.
    const X_EPS: f64 = 0.5;
    let mut underline_items_by_voice: std::collections::BTreeMap<i32, Vec<(f64, u8, f64)>> =
        std::collections::BTreeMap::new();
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

        if !grace_indices.is_empty() {
            // Place any grace notes at this position above the main note.
            let main_top = jianpu_center_y - JIANPU_FONT_SIZE / 2.0;
            let grace_y = main_top - JIANPU_GRACE_FONT_SIZE / 2.0 - JIANPU_GRACE_MAIN_GAP;
            for &k in &grace_indices {
                let grace_note = &measure.notes[k];
                if let Some(ref pitch) = grace_note.pitch {
                    let gx = note_positions[k];
                    let (digit, octave_dots, accidental) = pitch_to_jianpu(pitch, key_fifths_for_degree, key_mode);
                    draw_jianpu_note(svg, gx, grace_y, JIANPU_GRACE_FONT_SIZE, digit, octave_dots, accidental, 1, false);
                    draw_jianpu_underlines(svg, &[(gx, 1, grace_y + JIANPU_GRACE_FONT_SIZE * 0.48)], JIANPU_GRACE_FONT_SIZE);
                }
            }
            if main_indices.is_empty() {
                i += 1;
                continue;
            }
        }

        let all_rests = main_indices.iter().all(|&k| measure.notes[k].rest);
        if all_rests {
            let lead_idx = main_indices[0];
            let lead_rest = &measure.notes[lead_idx];
            // In single-line Jianpu, a rest means the staff is silent at that beat. If another
            // voice on the same staff is already sustaining a pitched note across this beat
            // (e.g. a dotted half in voice 1 while voice 2 has a half rest on beat 2), suppress
            // the secondary rest so it does not collide with the sustaining note's dashes.
            let rest_beat = note_beats.get(lead_idx).copied().unwrap_or(0.0);
            let covered_by_sounding = measure.notes.iter().enumerate().any(|(k, other)| {
                if other.rest || other.grace || other.staff.unwrap_or(1) != staff_filter {
                    return false;
                }
                let other_start = note_beats.get(k).copied().unwrap_or(0.0);
                let other_end = other_start + other.duration as f64 / div;
                other_start <= rest_beat + 1e-4 && rest_beat < other_end - 1e-4
            });
            if covered_by_sounding {
                i += 1;
                continue;
            }
            let duration_quarters = lead_rest.duration as f64 / div;
            let (underlines, dot, dashes) = duration_to_jianpu(duration_quarters, lead_rest.dot);
            draw_jianpu_note(svg, nx, jianpu_center_y, JIANPU_FONT_SIZE, 0, 0, None, underlines, dot);
            underline_items_by_voice
                .entry(lead_rest.voice.unwrap_or(TOP_VOICE))
                .or_default()
                .push((nx, underlines, jianpu_center_y + JIANPU_FONT_SIZE * 0.48));
            let rest_beat = note_beats.get(lead_idx).copied().unwrap_or(0.0);
            for k in 0..dashes {
                let dash_x = dash_x_for_beat(rest_beat + 1.0 + k as f64, nx);
                draw_jianpu_dash(svg, dash_x, jianpu_center_y, JIANPU_FONT_SIZE);
            }
            i += 1;
            continue;
        }

        // Among all non-grace notes on this staff at this position, sort highest MIDI pitch first for vertical stacking.
        let mut group_notes: Vec<(usize, &crate::model::Note)> = main_indices
            .iter()
            .map(|&k| (k, &measure.notes[k]))
            .collect();
        group_notes.sort_by_key(|(_, n)| {
            let rest_last = if n.rest { 1 } else { 0 };
            let midi = n.pitch.as_ref().map(|p| p.to_midi()).unwrap_or(0);
            (rest_last, std::cmp::Reverse(midi))
        });
        let lead = group_notes
            .first()
            .map(|(_, n)| *n)
            .unwrap_or(note);
        let duration_quarters = lead.duration as f64 / div;
        let (underlines, suffix_dot, suffix_dashes) = duration_to_jianpu(duration_quarters, lead.dot);

        let pitched_notes: Vec<&crate::model::Note> = group_notes
            .iter()
            .filter_map(|(_, n)| if !n.rest && n.pitch.is_some() { Some(*n) } else { None })
            .collect();

        let lead_idx = group_notes.first().map(|(idx, _)| *idx).unwrap_or(i);
        let lead_beat = note_beats.get(lead_idx).copied().unwrap_or(0.0);
        if pitched_notes.is_empty() {
            draw_jianpu_note(svg, nx, jianpu_center_y, JIANPU_FONT_SIZE, 0, 0, None, underlines, suffix_dot);
            underline_items_by_voice
                .entry(lead.voice.unwrap_or(TOP_VOICE))
                .or_default()
                .push((nx, underlines, jianpu_center_y + JIANPU_FONT_SIZE * 0.48));
            for k in 0..suffix_dashes {
                let dash_x = dash_x_for_beat(lead_beat + 1.0 + k as f64, nx);
                draw_jianpu_dash(svg, dash_x, jianpu_center_y, JIANPU_FONT_SIZE);
            }
        } else {
            let count = pitched_notes.len();
            let (font_size, step) = jianpu_chord_layout(count);
            // For same-voice chords, underline only the lowest note of that voice;
            // for distinct stacked voices (e.g. Soprano + Alto), underline each voice independently
            // using its own note duration and dot.
            let mut last_idx_for_voice: std::collections::HashMap<i32, usize> =
                std::collections::HashMap::new();
            for (idx, pn) in pitched_notes.iter().enumerate() {
                last_idx_for_voice.insert(pn.voice.unwrap_or(TOP_VOICE), idx);
            }
            for (idx, pn) in pitched_notes.iter().enumerate() {
                let ny = jianpu_center_y + (idx as f64 - (count - 1) as f64 / 2.0) * step;
                let voice = pn.voice.unwrap_or(TOP_VOICE);
                let is_voice_bottom = last_idx_for_voice.get(&voice).copied() == Some(idx);
                let pn_dur_q = pn.duration as f64 / div;
                let (pn_underlines, pn_dot, _) = duration_to_jianpu(pn_dur_q, pn.dot);
                if let Some(ref pitch) = pn.pitch {
                    let (digit, octave_dots, accidental) = pitch_to_jianpu(pitch, key_fifths_for_degree, key_mode);
                    let note_underlines = if is_voice_bottom { pn_underlines } else { 0 };
                    draw_jianpu_note(svg, nx, ny, font_size, digit, octave_dots, accidental, note_underlines, pn_dot);
                }
                if is_voice_bottom {
                    underline_items_by_voice
                        .entry(voice)
                        .or_default()
                        .push((nx, pn_underlines, ny + font_size * 0.48));
                }
            }
            for k in 0..suffix_dashes {
                let dash_x = dash_x_for_beat(lead_beat + 1.0 + k as f64, nx);
                draw_jianpu_dash(svg, dash_x, jianpu_center_y, JIANPU_FONT_SIZE);
            }
        }

        // If this group is the start of a tuplet, draw bracket (tie) at the top with the number on it.
        let first_in_group = group_indices.iter().min().copied().unwrap_or(i);
        if let Some((tuplet_indices, actual_notes)) = tuplet_groups.iter().find(|(indices, _)| !indices.is_empty() && indices[0] == first_in_group) {
            let last_idx = *tuplet_indices.last().unwrap_or(&first_in_group);
            if last_idx < note_positions.len() {
                let x_first = note_positions[first_in_group];
                let x_last = note_positions[last_idx];
                let center_x = (x_first + x_last) / 2.0;
                const JIANPU_TUPLET_FONT: f64 = 11.0;
                const JIANPU_TUPLET_ABOVE: f64 = 26.0;  // bracket above the digits/octave dots
                const JIANPU_TUPLET_BRACKET_PAD: f64 = 4.0;
                const JIANPU_TUPLET_BRACKET_HOOK: f64 = 5.0;
                let bracket_y = jianpu_center_y - JIANPU_TUPLET_ABOVE;
                let x_left = x_first - JIANPU_TUPLET_BRACKET_PAD;
                let x_right = x_last + JIANPU_TUPLET_BRACKET_PAD;
                svg.line(x_left, bracket_y, x_right, bracket_y, NOTE_COLOR, 1.0);
                svg.line(x_left, bracket_y, x_left, bracket_y + JIANPU_TUPLET_BRACKET_HOOK, NOTE_COLOR, 1.0);
                svg.line(x_right, bracket_y, x_right, bracket_y + JIANPU_TUPLET_BRACKET_HOOK, NOTE_COLOR, 1.0);
                let num_str = actual_notes.to_string();
                svg.text(
                    center_x,
                    bracket_y - 2.0,
                    &num_str,
                    JIANPU_TUPLET_FONT,
                    "normal",
                    NOTE_COLOR,
                    "middle",
                    Some("middle"),
                );
            }
        }

        i += 1;
    }

    for items in underline_items_by_voice.values() {
        draw_jianpu_underlines(svg, items, JIANPU_FONT_SIZE);
    }
}
