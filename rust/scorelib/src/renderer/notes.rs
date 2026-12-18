//! Note, rest, beam, accidental, and ledger line rendering.

use crate::model::*;
use super::constants::*;
use super::glyphs::*;
use super::svg_builder::{SvgBuilder, vexflow_outline_to_svg, vf_outline_to_svg};
use super::beat_map::{pitch_to_staff_y, is_filled_note, note_x_positions_from_beat_map, compute_note_beat_times};
use super::tuplet::find_tuplet_groups;

// ── Grace note constants ─────────────────────────────────────────────
const GRACE_SCALE: f64 = 0.66;
const GRACE_NOTEHEAD_RX: f64 = NOTEHEAD_RX * GRACE_SCALE;
const GRACE_NOTEHEAD_RY: f64 = NOTEHEAD_RY * GRACE_SCALE;
const GRACE_STEM_LENGTH: f64 = STEM_LENGTH * GRACE_SCALE;
const GRACE_STEM_WIDTH: f64 = STEM_WIDTH * 0.85;
const GRACE_FLAG_GLYPH_SCALE: f64 = FLAG_GLYPH_SCALE * GRACE_SCALE;

/// Horizontal offset (in SVG units) applied to colliding noteheads (diatonic seconds
/// or incompatible unisons at the same beat) so adjacent tilted noteheads kiss cleanly
/// without a gap (matching MuseScore).
const SECOND_COLLISION_OFFSET_X: f64 = NOTEHEAD_RX * 2.0 - 1.5;

/// Standard engraving stem direction for a note or chord spanning `[min_y, max_y]`:
/// - Honors explicit MusicXML `<stem>` when present.
/// - Otherwise compares distance of the outermost noteheads from the middle staff line;
///   ties (including a single note on the middle line) break **down** (matching MuseScore / Gould).
pub(super) fn stem_up_for_range(stem_attr: Option<&str>, min_y: f64, max_y: f64, staff_y: f64) -> bool {
    match stem_attr {
        Some("up") => true,
        Some("down") => false,
        _ => {
            let mid = staff_y + 20.0;
            let above_dist = mid - min_y; // > 0 when above middle line
            let below_dist = max_y - mid; // > 0 when below middle line
            below_dist > above_dist + 0.1
        }
    }
}

/// Compute `(notehead_xs, stem_xs)` for all notes in `measure`, starting from the beat map
/// and applying standard engraving horizontal offsets when simultaneous notes on the same
/// staff are a diatonic second apart (5.0 px vertical distance) or share a unison with
/// incompatible notehead shapes (e.g. whole note + half/filled note):
///
/// - **Different voices**: the lower-pitched voice shifts right by `SECOND_COLLISION_OFFSET_X`
///   (both its notehead and its stem move together).
/// - **Same-voice chords**: the displaced note of a second shifts to the opposite side of the
///   stem while the stem remains at the chord's anchor column.
pub(super) fn compute_note_x_positions_with_collision_offsets(
    measure: &Measure,
    staff_y: f64,
    clef: Option<&Clef>,
    divisions: i32,
    transpose_octave: i32,
    staff_filter: Option<i32>,
    beat_x_map: &[(f64, f64)],
) -> (Vec<f64>, Vec<f64>) {
    let base_positions = note_x_positions_from_beat_map(&measure.notes, divisions, beat_x_map);
    let beat_times = compute_note_beat_times(&measure.notes, divisions.max(1));
    let mut notehead_xs = base_positions.clone();
    let mut stem_xs = base_positions.clone();

    if measure.notes.is_empty() {
        return (notehead_xs, stem_xs);
    }

    struct NoteEntry {
        idx: usize,
        voice: i32,
        y: f64,
        is_whole: bool,
        is_filled: bool,
    }

    // Group simultaneous pitched, non-grace, non-rest notes on this staff by musical beat time
    // (immune to narrow-screen pixel compression).
    let mut buckets: std::collections::BTreeMap<i64, Vec<NoteEntry>> = std::collections::BTreeMap::new();
    for (i, note) in measure.notes.iter().enumerate() {
        if i >= base_positions.len() { break; }
        if note.rest || note.grace { continue; }
        if let Some(sf) = staff_filter {
            if note.staff.unwrap_or(1) != sf { continue; }
        }
        let Some(ref pitch) = note.pitch else { continue; };
        let y = staff_y + pitch_to_staff_y(pitch, clef, transpose_octave);
        let is_whole = note.note_type.as_deref() == Some("whole");
        let is_filled = is_filled_note(note.note_type.as_deref());
        let beat = beat_times.get(i).copied().unwrap_or(0.0);
        let beat_bucket = (beat * 1000.0).round() as i64;
        buckets.entry(beat_bucket).or_default().push(NoteEntry {
            idx: i,
            voice: note.voice.unwrap_or(1),
            y,
            is_whole,
            is_filled,
        });
    }

    for entries in buckets.values() {
        if entries.len() < 2 { continue; }

        // Group notes at this beat by voice.
        let mut by_voice: std::collections::BTreeMap<i32, Vec<&NoteEntry>> = std::collections::BTreeMap::new();
        for e in entries {
            by_voice.entry(e.voice).or_default().push(e);
        }

        // 1. Within-voice chord seconds (only shifts notehead_xs, keeps stem_xs on the column).
        for v_notes in by_voice.values() {
            if v_notes.len() < 2 { continue; }
            let v_min_y = v_notes.iter().map(|n| n.y).fold(f64::INFINITY, f64::min);
            let v_max_y = v_notes.iter().map(|n| n.y).fold(f64::NEG_INFINITY, f64::max);
            let stem_up = stem_up_for_range(
                measure.notes[v_notes[0].idx].stem.as_deref(),
                v_min_y,
                v_max_y,
                staff_y,
            );
            let mut sorted = v_notes.clone();
            if stem_up {
                // Up-stem: walk bottom-to-top (largest y to smallest y); upper note of a 2nd shifts right.
                sorted.sort_by(|a, b| b.y.partial_cmp(&a.y).unwrap_or(std::cmp::Ordering::Equal));
                let mut prev_shifted = false;
                for w in sorted.windows(2) {
                    let diff = (w[0].y - w[1].y).abs();
                    if diff > 1.5 && diff <= 6.5 && !prev_shifted {
                        notehead_xs[w[1].idx] += SECOND_COLLISION_OFFSET_X;
                        prev_shifted = true;
                    } else {
                        prev_shifted = false;
                    }
                }
            } else {
                // Down-stem: walk top-to-bottom (smallest y to largest y); lower note of a 2nd shifts left.
                sorted.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal));
                let mut prev_shifted = false;
                for w in sorted.windows(2) {
                    let diff = (w[1].y - w[0].y).abs();
                    if diff > 1.5 && diff <= 6.5 && !prev_shifted {
                        notehead_xs[w[1].idx] -= SECOND_COLLISION_OFFSET_X;
                        prev_shifted = true;
                    } else {
                        prev_shifted = false;
                    }
                }
            }
        }

        // 2. Cross-voice collisions (seconds & incompatible unisons).
        if by_voice.len() >= 2 {
            // Order voices from highest pitch (smallest mean y) to lowest pitch; tie-break by voice number.
            let mut voice_groups: Vec<(i32, f64, Vec<&NoteEntry>)> = by_voice
                .into_iter()
                .map(|(v, ns)| {
                    let mean_y = ns.iter().map(|n| n.y).sum::<f64>() / ns.len() as f64;
                    (v, mean_y, ns)
                })
                .collect();
            voice_groups.sort_by(|a, b| {
                a.1.partial_cmp(&b.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.0.cmp(&b.0))
            });

            let mut unshifted_notes: Vec<&NoteEntry> = Vec::new();
            for (gi, (_, _, ns)) in voice_groups.iter().enumerate() {
                if gi == 0 {
                    unshifted_notes.extend(ns.iter().copied());
                    continue;
                }
                let collides = ns.iter().any(|n| {
                    unshifted_notes.iter().any(|u| {
                        let dy = (n.y - u.y).abs();
                        let is_second = dy >= 3.5 && dy <= 6.5;
                        let is_incompatible_unison =
                            dy < 1.5 && (n.is_whole != u.is_whole || n.is_filled != u.is_filled);
                        is_second || is_incompatible_unison
                    })
                });
                if collides {
                    for n in ns {
                        notehead_xs[n.idx] += SECOND_COLLISION_OFFSET_X;
                        stem_xs[n.idx] += SECOND_COLLISION_OFFSET_X;
                    }
                } else {
                    unshifted_notes.extend(ns.iter().copied());
                }
            }
        }
    }

    (notehead_xs, stem_xs)
}

pub(super) fn render_notes(
    svg: &mut SvgBuilder,
    measure: &Measure,
    staff_y: f64,
    clef: Option<&Clef>,
    divisions: i32,
    transpose_octave: i32,
    staff_filter: Option<i32>,
    beat_x_map: &[(f64, f64)],
    measure_x: f64,
    measure_w: f64,
) {
    if measure.notes.is_empty() {
        return;
    }

    let base_positions = note_x_positions_from_beat_map(&measure.notes, divisions, beat_x_map);
    let (note_positions, stem_positions) = compute_note_x_positions_with_collision_offsets(
        measure, staff_y, clef, divisions, transpose_octave, staff_filter, beat_x_map,
    );
    let measure_center_x = measure_x + measure_w / 2.0;

    let staff_note_count = measure.notes.iter().filter(|n| {
        if n.grace { return false; }
        if let Some(sf) = staff_filter {
            n.staff.unwrap_or(1) == sf
        } else {
            true
        }
    }).count();
    let is_solo_rest = staff_note_count == 1
        && measure.notes.iter().any(|n| {
            if n.grace { return false; }
            let on_staff = if let Some(sf) = staff_filter {
                n.staff.unwrap_or(1) == sf
            } else { true };
            on_staff && n.rest
        });

    let beam_groups = find_beam_groups(measure, staff_filter);

    for (i, note) in measure.notes.iter().enumerate() {
        if let Some(sf) = staff_filter {
            let note_staff = note.staff.unwrap_or(1);
            if note_staff != sf { continue; }
        }

        let nx = note_positions[i];

        if note.rest {
            let is_whole_measure_rest = note.measure_rest || note.note_type.is_none();
            let rest_x = if is_whole_measure_rest || is_solo_rest {
                measure_center_x
            } else {
                nx
            };
            render_rest(svg, rest_x, staff_y, note.note_type.as_deref(), is_whole_measure_rest, note.dot);
            continue;
        }

        if note.grace {
            if let Some(ref pitch) = note.pitch {
                let note_y = staff_y + pitch_to_staff_y(pitch, clef, transpose_octave);
                render_grace_note(svg, note, nx, note_y, staff_y);
            }
            continue;
        }

        if let Some(ref pitch) = note.pitch {
            let note_y = staff_y + pitch_to_staff_y(pitch, clef, transpose_octave);

            render_ledger_lines(svg, nx, note_y, staff_y);

            let filled = is_filled_note(note.note_type.as_deref());
            let is_whole = note.note_type.as_deref() == Some("whole");
            svg.notehead(nx, note_y, filled);

            if note.dot {
                // Standard engraving: a dot on a staff/ledger line shifts up into the space above.
                let half_steps = ((note_y - staff_y) / (STAFF_LINE_SPACING / 2.0)).round() as i32;
                let on_line = half_steps % 2 == 0;
                let dot_y = if on_line { note_y - 4.5 } else { note_y };
                svg.circle(nx + NOTEHEAD_RX + 4.0, dot_y, 1.8, NOTE_COLOR);
            }

            if let Some(ref acc) = note.accidental {
                let acc_anchor_x = nx.min(base_positions[i]);
                render_accidental(svg, acc_anchor_x - NOTEHEAD_RX - 4.0, note_y, acc);
            }

            // Draw stem only for principal notes (not chord notes).
            // For chords, the principal note draws a stem that spans
            // from the outermost notehead to the standard stem length.
            if !is_whole && !note.chord {
                let in_beam = note.beams.iter().any(|b|
                    b.beam_type == "begin" || b.beam_type == "continue" || b.beam_type == "end");

                if !in_beam {
                    // Find the y-range of all chord notes that follow this principal note
                    let mut min_y = note_y; // topmost (smallest y)
                    let mut max_y = note_y; // bottommost (largest y)
                    for j in (i + 1)..measure.notes.len() {
                        let cn = &measure.notes[j];
                        if !cn.chord { break; }
                        if let Some(sf) = staff_filter {
                            if cn.staff.unwrap_or(1) != sf { continue; }
                        }
                        if let Some(ref cp) = cn.pitch {
                            let cy = staff_y + pitch_to_staff_y(cp, clef, transpose_octave);
                            if cy < min_y { min_y = cy; }
                            if cy > max_y { max_y = cy; }
                        }
                    }

                    let stem_up = stem_up_for_range(note.stem.as_deref(), min_y, max_y, staff_y);

                    let flag_count = note.note_type.as_deref().map_or(0, |nt| match nt {
                        "eighth" => 1,
                        "16th" => 2,
                        "32nd" => 3,
                        "64th" => 4,
                        _ => 0,
                    });

                    let stem_extra = match flag_count {
                        2 => 4.0,
                        3 => 9.0,
                        4 => 13.0,
                        _ => 0.0,
                    };
                    let stem_len = STEM_LENGTH + stem_extra;

                    let stem_nx = stem_positions[i];
                    let (sx, sy1, sy2) = if stem_up {
                        // Stem goes up: start from bottommost note, end above topmost
                        (stem_nx + NOTEHEAD_RX - 1.0, max_y, min_y - stem_len)
                    } else {
                        // Stem goes down: start from topmost note, end below bottommost
                        (stem_nx - NOTEHEAD_RX + 1.0, min_y, max_y + stem_len)
                    };
                    svg.line(sx, sy1, sx, sy2, NOTE_COLOR, STEM_WIDTH);

                    if flag_count > 0 {
                        render_flags(svg, sx, sy2, flag_count, stem_up);
                    }
                }
            }
        }
    }

    for group in &beam_groups {
        render_beam_group(svg, measure, &stem_positions, staff_y, clef, transpose_octave, group);
    }

    let tuplet_groups = find_tuplet_groups(measure, staff_filter);
    for (group, actual_notes) in &tuplet_groups {
        render_tuplet_group(
            svg,
            measure,
            &stem_positions,
            staff_y,
            clef,
            transpose_octave,
            group,
            *actual_notes,
        );
    }
}

// ── Grace note rendering ────────────────────────────────────────────

fn render_grace_note(
    svg: &mut SvgBuilder,
    note: &Note,
    nx: f64,
    note_y: f64,
    staff_y: f64,
) {
    let rx = GRACE_NOTEHEAD_RX;
    let ry = GRACE_NOTEHEAD_RY;

    svg.elements.push(format!(
        r#"<ellipse cx="{:.1}" cy="{:.1}" rx="{:.1}" ry="{:.1}" fill="{}" stroke="none" stroke-width="0" transform="rotate(-15,{:.1},{:.1})"/>"#,
        nx, note_y, rx, ry, NOTE_COLOR, nx, note_y
    ));

    if let Some(ref acc) = note.accidental {
        render_accidental(svg, nx - rx - 3.0, note_y, acc);
    }

    let stem_up = match note.stem.as_deref() {
        Some("up") => true,
        Some("down") => false,
        _ => note_y >= staff_y + 20.0,
    };

    let flag_count = note.note_type.as_deref().map_or(1, |nt| match nt {
        "eighth" => 1,
        "16th" => 2,
        "32nd" => 3,
        "64th" => 4,
        _ => 1,
    });

    let stem_extra = match flag_count {
        2 => 3.0,
        3 => 6.0,
        4 => 9.0,
        _ => 0.0,
    };
    let stem_len = GRACE_STEM_LENGTH + stem_extra;

    let (sx, sy1, sy2) = if stem_up {
        (nx + rx - 0.5, note_y, note_y - stem_len)
    } else {
        (nx - rx + 0.5, note_y, note_y + stem_len)
    };
    svg.line(sx, sy1, sx, sy2, NOTE_COLOR, GRACE_STEM_WIDTH);

    if flag_count > 0 {
        render_grace_flags(svg, sx, sy2, flag_count, stem_up);
    }

    if note.grace_slash {
        let slash_len = 7.0;
        let slash_mid_y = if stem_up {
            note_y - stem_len * 0.4
        } else {
            note_y + stem_len * 0.4
        };
        let (x1, y1) = (sx - slash_len * 0.5, slash_mid_y + slash_len * 0.4);
        let (x2, y2) = (sx + slash_len * 0.5, slash_mid_y - slash_len * 0.4);
        svg.line(x1, y1, x2, y2, NOTE_COLOR, 1.0);
    }
}

fn render_grace_flags(svg: &mut SvgBuilder, stem_x: f64, stem_end_y: f64, count: usize, stem_up: bool) {
    let outline = match (count, stem_up) {
        (1, true)  => FLAG_8TH_UP,
        (1, false) => FLAG_8TH_DOWN,
        (2, true)  => FLAG_16TH_UP,
        (2, false) => FLAG_16TH_DOWN,
        (3, true)  => FLAG_32ND_UP,
        (3, false) => FLAG_32ND_DOWN,
        (4, true)  => FLAG_64TH_UP,
        (4, false) => FLAG_64TH_DOWN,
        _ => return,
    };

    let s = GRACE_FLAG_GLYPH_SCALE;
    let path = vexflow_outline_to_svg(outline, s, stem_x, stem_end_y);
    svg.path(&path, NOTE_COLOR, NOTE_COLOR, 0.2);
}

// ── Rest rendering ──────────────────────────────────────────────────

/// Dot radius and horizontal offset (right of rest symbol) for dotted rests.
const REST_DOT_R: f64 = 1.8;
const REST_DOT_OFFSET_X: f64 = 11.0;

fn render_rest(svg: &mut SvgBuilder, x: f64, staff_y: f64, note_type: Option<&str>, measure_rest: bool, dot: bool) {
    if measure_rest {
        svg.rect(x - 7.0, staff_y + 10.0, 14.0, 5.0, REST_COLOR, "none", 0.0);
        return;
    }
    let note_type = note_type.unwrap_or("quarter");
    match note_type {
        "whole" => {
            svg.rect(x - 7.0, staff_y + 10.0, 14.0, 5.0, REST_COLOR, "none", 0.0);
            if dot {
                svg.circle(x + REST_DOT_OFFSET_X, staff_y + 12.5, REST_DOT_R, REST_COLOR);
            }
        }
        "half" => {
            svg.rect(x - 7.0, staff_y + 15.0, 14.0, 5.0, REST_COLOR, "none", 0.0);
            if dot {
                svg.circle(x + REST_DOT_OFFSET_X, staff_y + 17.5, REST_DOT_R, REST_COLOR);
            }
        }
        "quarter" => {
            let path = vf_outline_to_svg(VF_QUARTER_REST, VF_GLYPH_SCALE);
            let gx = x - 4.0;
            let gy = staff_y + 20.0;
            svg.elements.push(format!(
                r#"<path d="{}" fill="{}" transform="translate({:.1},{:.1})"/>"#,
                path, REST_COLOR, gx, gy
            ));
            if dot {
                svg.circle(x + REST_DOT_OFFSET_X, staff_y + 20.0, REST_DOT_R, REST_COLOR);
            }
        }
        "eighth" => {
            let path = vf_outline_to_svg(VF_EIGHTH_REST, VF_GLYPH_SCALE);
            let gx = x - 5.0;
            let gy = staff_y + 20.0;
            svg.elements.push(format!(
                r#"<path d="{}" fill="{}" transform="translate({:.1},{:.1})"/>"#,
                path, REST_COLOR, gx, gy
            ));
            if dot {
                svg.circle(x + REST_DOT_OFFSET_X, staff_y + 20.0, REST_DOT_R, REST_COLOR);
            }
        }
        "16th" => {
            let path = vf_outline_to_svg(VF_16TH_REST, VF_GLYPH_SCALE);
            let gx = x - 6.0;
            let gy = staff_y + 20.0;
            svg.elements.push(format!(
                r#"<path d="{}" fill="{}" transform="translate({:.1},{:.1})"/>"#,
                path, REST_COLOR, gx, gy
            ));
            if dot {
                svg.circle(x + REST_DOT_OFFSET_X, staff_y + 20.0, REST_DOT_R, REST_COLOR);
            }
        }
        _ => {
            svg.rect(x - 7.0, staff_y + 10.0, 14.0, 5.0, REST_COLOR, "none", 0.0);
            if dot {
                svg.circle(x + REST_DOT_OFFSET_X, staff_y + 12.5, REST_DOT_R, REST_COLOR);
            }
        }
    }
}

// ── Accidental rendering ────────────────────────────────────────────

fn render_accidental(svg: &mut SvgBuilder, x: f64, y: f64, accidental: &str) {
    match accidental {
        "sharp" => svg.sharp_glyph(x - 4.5, y),
        "flat" => svg.flat_glyph(x - 3.5, y),
        "natural" => svg.natural_glyph(x - 3.5, y),
        "double-sharp" => svg.double_sharp_glyph(x - 5.0, y),
        "flat-flat" => svg.double_flat_glyph(x - 6.5, y),
        _ => {}
    }
}

// ── Flag rendering ──────────────────────────────────────────────────

fn render_flags(svg: &mut SvgBuilder, stem_x: f64, stem_end_y: f64, count: usize, stem_up: bool) {
    let outline = match (count, stem_up) {
        (1, true)  => FLAG_8TH_UP,
        (1, false) => FLAG_8TH_DOWN,
        (2, true)  => FLAG_16TH_UP,
        (2, false) => FLAG_16TH_DOWN,
        (3, true)  => FLAG_32ND_UP,
        (3, false) => FLAG_32ND_DOWN,
        (4, true)  => FLAG_64TH_UP,
        (4, false) => FLAG_64TH_DOWN,
        _ => return,
    };

    let s = FLAG_GLYPH_SCALE;
    let path = vexflow_outline_to_svg(outline, s, stem_x, stem_end_y);
    svg.path(&path, NOTE_COLOR, NOTE_COLOR, 0.3);
}

// ── Ledger lines ────────────────────────────────────────────────────

fn render_ledger_lines(svg: &mut SvgBuilder, x: f64, note_y: f64, staff_y: f64) {
    let top = staff_y;
    let bottom = staff_y + STAFF_HEIGHT;

    if note_y < top {
        let mut y = top - STAFF_LINE_SPACING;
        while y >= note_y - 1.0 {
            svg.line(
                x - NOTEHEAD_RX - LEDGER_LINE_EXTEND,
                y,
                x + NOTEHEAD_RX + LEDGER_LINE_EXTEND,
                y,
                STAFF_COLOR, LEDGER_LINE_WIDTH,
            );
            y -= STAFF_LINE_SPACING;
        }
    }

    if note_y > bottom {
        let mut y = bottom + STAFF_LINE_SPACING;
        while y <= note_y + 1.0 {
            svg.line(
                x - NOTEHEAD_RX - LEDGER_LINE_EXTEND,
                y,
                x + NOTEHEAD_RX + LEDGER_LINE_EXTEND,
                y,
                STAFF_COLOR, LEDGER_LINE_WIDTH,
            );
            y += STAFF_LINE_SPACING;
        }
    }
}

// ── Beam rendering ──────────────────────────────────────────────────

fn render_tuplet_group(
    svg: &mut SvgBuilder,
    measure: &Measure,
    note_positions: &[f64],
    staff_y: f64,
    clef: Option<&Clef>,
    transpose_octave: i32,
    group: &[usize],
    actual_notes: i32,
) {
    if group.is_empty() {
        return;
    }
    let first_idx = group[0];
    let last_idx = match group.last() {
        Some(&idx) => idx,
        None => return,
    };
    let first_note = &measure.notes[first_idx];
    let x_first = note_positions[first_idx];
    let x_last = note_positions[last_idx];
    let center_x = (x_first + x_last) / 2.0;

    let mut min_y = staff_y + 50.0;
    let mut max_y = staff_y;
    for &idx in group {
        if let Some(ref pitch) = measure.notes[idx].pitch {
            let note_y = staff_y + pitch_to_staff_y(pitch, clef, transpose_octave);
            if note_y < min_y {
                min_y = note_y;
            }
            if note_y > max_y {
                max_y = note_y;
            }
        }
    }
    let middle_line = staff_y + 20.0;
    let stem_up = first_note.stem.as_deref() == Some("down")
        || (first_note.stem.is_none() && (min_y + max_y) / 2.0 >= middle_line);

    const TUPLET_FONT_SIZE: f64 = 12.0;
    const TUPLET_OFFSET: f64 = 14.0;
    const TUPLET_BRACKET_PAD: f64 = 3.0;  // horizontal extension past first/last note
    const TUPLET_BRACKET_HOOK: f64 = 4.0; // short vertical hook at each end
    let num_str = actual_notes.to_string();
    let y = if stem_up {
        (min_y + max_y) / 2.0 - TUPLET_OFFSET
    } else {
        (min_y + max_y) / 2.0 + TUPLET_OFFSET
    };
    // Bracket (tie) line spanning the group, with the number on it
    let x_left = x_first - TUPLET_BRACKET_PAD;
    let x_right = x_last + TUPLET_BRACKET_PAD;
    svg.line(x_left, y, x_right, y, NOTE_COLOR, 1.0);
    if stem_up {
        svg.line(x_left, y, x_left, y + TUPLET_BRACKET_HOOK, NOTE_COLOR, 1.0);
        svg.line(x_right, y, x_right, y + TUPLET_BRACKET_HOOK, NOTE_COLOR, 1.0);
    } else {
        svg.line(x_left, y, x_left, y - TUPLET_BRACKET_HOOK, NOTE_COLOR, 1.0);
        svg.line(x_right, y, x_right, y - TUPLET_BRACKET_HOOK, NOTE_COLOR, 1.0);
    }
    let num_y = if stem_up { y + 2.0 } else { y - 2.0 };
    svg.text(
        center_x,
        num_y,
        &num_str,
        TUPLET_FONT_SIZE,
        "normal",
        NOTE_COLOR,
        "middle",
        Some("middle"),
    );
}

fn find_beam_groups(measure: &Measure, staff_filter: Option<i32>) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut current_group: Vec<usize> = Vec::new();

    for (i, note) in measure.notes.iter().enumerate() {
        if note.chord || note.rest || note.grace {
            continue;
        }
        if let Some(sf) = staff_filter {
            if note.staff.unwrap_or(1) != sf { continue; }
        }
        let has_beam_begin = note.beams.iter().any(|b| b.number == 1 && b.beam_type == "begin");
        let has_beam_cont = note.beams.iter().any(|b| b.number == 1 && b.beam_type == "continue");
        let has_beam_end = note.beams.iter().any(|b| b.number == 1 && b.beam_type == "end");

        if has_beam_begin {
            current_group = vec![i];
        } else if has_beam_cont {
            current_group.push(i);
        } else if has_beam_end {
            current_group.push(i);
            if current_group.len() >= 2 {
                groups.push(current_group.clone());
            }
            current_group.clear();
        }
    }

    groups
}

fn render_beam_group(
    svg: &mut SvgBuilder,
    measure: &Measure,
    note_positions: &[f64],
    staff_y: f64,
    clef: Option<&Clef>,
    transpose_octave: i32,
    group: &[usize],
) {
    if group.len() < 2 {
        return;
    }

    struct BeamNote { x: f64, min_y: f64, max_y: f64, stem_x: f64 }
    let mut notes: Vec<BeamNote> = Vec::new();

    for &idx in group {
        let note = &measure.notes[idx];
        let nx = note_positions[idx];
        if let Some(ref pitch) = note.pitch {
            let note_y = staff_y + pitch_to_staff_y(pitch, clef, transpose_octave);
            // Find the y-range including any chord notes following this principal note
            let mut min_y = note_y;
            let mut max_y = note_y;
            for j in (idx + 1)..measure.notes.len() {
                let cn = &measure.notes[j];
                if !cn.chord { break; }
                if let Some(ref cp) = cn.pitch {
                    let cy = staff_y + pitch_to_staff_y(cp, clef, transpose_octave);
                    if cy < min_y { min_y = cy; }
                    if cy > max_y { max_y = cy; }
                }
            }
            notes.push(BeamNote { x: nx, min_y, max_y, stem_x: 0.0 });
        }
    }
    if notes.len() < 2 { return; }

    let group_min_y = notes.iter().map(|n| n.min_y).fold(f64::INFINITY, f64::min);
    let group_max_y = notes.iter().map(|n| n.max_y).fold(f64::NEG_INFINITY, f64::max);

    let first_note = &measure.notes[group[0]];
    let stem_up = stem_up_for_range(first_note.stem.as_deref(), group_min_y, group_max_y, staff_y);

    for n in &mut notes {
        n.stem_x = if stem_up { n.x + NOTEHEAD_RX - 1.0 } else { n.x - NOTEHEAD_RX + 1.0 };
    }

    let (first_anchor, last_anchor, first_x, last_x) = match (notes.first(), notes.last()) {
        (Some(a), Some(b)) => (
            if stem_up { a.min_y } else { a.max_y },
            if stem_up { b.min_y } else { b.max_y },
            a.stem_x,
            b.stem_x,
        ),
        _ => return,
    };

    // Standard engraving: flatten concave beam contours (interior note extends past both endpoints),
    // and cap beam rise to 1.5 staff spaces with a gentle max slope (matching MuseScore).
    let is_concave = notes.len() >= 3 && notes[1..notes.len() - 1].iter().any(|n| {
        if stem_up {
            n.min_y < first_anchor.min(last_anchor) - 0.5
        } else {
            n.max_y > first_anchor.max(last_anchor) + 0.5
        }
    });

    let first_stem_end = if stem_up { first_anchor - STEM_LENGTH }
                         else { first_anchor + STEM_LENGTH };
    let last_stem_end  = if stem_up { last_anchor - STEM_LENGTH }
                         else { last_anchor + STEM_LENGTH };
    let beam_dx = last_x - first_x;

    let slope = if is_concave || beam_dx.abs() <= 0.1 {
        0.0
    } else {
        let max_rise = 1.5 * STAFF_LINE_SPACING;
        let clamped_dy = (last_stem_end - first_stem_end).clamp(-max_rise, max_rise);
        (clamped_dy / beam_dx).clamp(-0.22, 0.22)
    };
    let mid_beam_y = (first_stem_end + last_stem_end) / 2.0;
    let mid_beam_x = (first_x + last_x) / 2.0;
    let beam_y = |sx: f64| mid_beam_y + slope * (sx - mid_beam_x);

    let min_stem = 18.0;
    let mut beam_shift = 0.0_f64;
    for n in &notes {
        // Use the notehead closest to the beam for min-stem clearance.
        let near_y = if stem_up { n.min_y } else { n.max_y };
        let by = beam_y(n.stem_x) + beam_shift;
        if stem_up {
            let clearance = near_y - by;
            if clearance < min_stem {
                beam_shift -= min_stem - clearance;
            }
        } else {
            let clearance = by - near_y;
            if clearance < min_stem {
                beam_shift += min_stem - clearance;
            }
        }
    }

    let beam_y_adj = |sx: f64| beam_y(sx) + beam_shift;

    for n in &notes {
        let by = beam_y_adj(n.stem_x);
        // Stem spans from outermost notehead to beam line
        let stem_start = if stem_up { n.max_y } else { n.min_y };
        svg.line(n.stem_x, stem_start, n.stem_x, by, NOTE_COLOR, STEM_WIDTH);
    }

    let by_first = beam_y_adj(first_x);
    let by_last  = beam_y_adj(last_x);
    svg.beam_line(first_x, by_first, last_x, by_last, BEAM_THICKNESS);

    let has_16th = group.iter().any(|&idx| {
        measure.notes[idx].beams.iter().any(|b| b.number == 2)
    });
    if has_16th && notes.len() >= 2 {
        let offset = if stem_up { BEAM_THICKNESS + 3.0 } else { -(BEAM_THICKNESS + 3.0) };
        svg.beam_line(
            first_x, by_first + offset,
            last_x, by_last + offset,
            BEAM_THICKNESS,
        );
    }
}
