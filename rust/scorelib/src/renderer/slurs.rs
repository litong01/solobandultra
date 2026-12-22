//! Slur rendering (OSMD-style double-bezier filled shape).

use crate::model::*;
use super::svg_builder::SvgBuilder;
use super::beat_map::pitch_to_staff_y;
use super::notes::compute_note_x_positions_with_collision_offsets;

const SLUR_COLOR: &str = "#1a1a1a";
const SLUR_NOTEHEAD_Y_OFFSET: f64 = 3.0;
/// Extra upward offset for jianpu slurs above `note_top_y` (already above digit & high octave dots).
const JIANPU_SLUR_TOP_PAD: f64 = 2.0;
/// Extra vertical lift when a slur overlaps a tie (double slur, GB/T 46845—2025 §7.10.2.2a)
/// so the tie sits below and the slur arches cleanly over it.
const JIANPU_DOUBLE_SLUR_LIFT: f64 = 9.0;
const SLUR_ENDPOINT_THICKNESS: f64 = 0.5;
const SLUR_MID_THICKNESS: f64 = 1.5;
const SLUR_HEIGHT_FACTOR: f64 = 0.15;
const SLUR_MIN_HEIGHT: f64 = 5.0;
const SLUR_MAX_HEIGHT: f64 = 25.0;

/// Recorded position of a slur start event.
#[derive(Clone, Debug)]
pub(super) struct SlurStart {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) stem_up: bool,
    pub(super) placement: Option<String>,
    pub(super) staff_y: f64,
    /// Extreme interior notehead y coordinates seen while this slur is open (for collision avoidance).
    pub(super) interior_min_y: f64,
    pub(super) interior_max_y: f64,
}

/// Collect slur positions for all notes in a single measure/staff and
/// process start/stop events.
pub(super) fn collect_and_render_slurs_for_measure(
    svg: &mut SvgBuilder,
    measure: &Measure,
    staff_y: f64,
    clef: Option<&Clef>,
    divisions: i32,
    transpose_octave: i32,
    staff_filter: Option<i32>,
    beat_x_map: &[(f64, f64)],
    open_slurs: &mut std::collections::HashMap<i32, SlurStart>,
) {
    if measure.notes.is_empty() {
        return;
    }
    if open_slurs.is_empty() && !measure.notes.iter().any(|n| !n.slurs.is_empty()) {
        return;
    }

    let (note_positions, _) = compute_note_x_positions_with_collision_offsets(
        measure, staff_y, clef, divisions, transpose_octave, staff_filter, beat_x_map,
    );

    // Detect whether this staff has multiple voices in this measure (polyphony).
    // In single-voice music, slurs sit on the notehead side (!stem_up).
    // In multi-voice polyphony on one staff, slurs sit on the stem side (stem_up -> above,
    // stem_down -> below) so each voice's slur stays clear of the other voice (matching MuseScore).
    let mut seen_voices = std::collections::HashSet::new();
    for note in &measure.notes {
        if note.rest || note.grace { continue; }
        if let Some(sf) = staff_filter {
            if note.staff.unwrap_or(1) != sf { continue; }
        }
        seen_voices.insert(note.voice.unwrap_or(1));
    }
    let multi_voice = seen_voices.len() >= 2;

    for (i, note) in measure.notes.iter().enumerate() {
        if let Some(sf) = staff_filter {
            if note.staff.unwrap_or(1) != sf { continue; }
        }

        if note.rest { continue; }

        let nx = note_positions[i];

        let (note_y, stem_up) = if let Some(ref pitch) = note.pitch {
            let ny = staff_y + pitch_to_staff_y(pitch, clef, transpose_octave);
            let su = match note.stem.as_deref() {
                Some("up") => true,
                Some("down") => false,
                _ => ny > staff_y + 20.0 + 0.1,
            };
            (ny, su)
        } else {
            (staff_y + 20.0, true)
        };

        // Record this note's vertical extent against any currently open slurs so their curves
        // arch clear of interior noteheads instead of slicing through them.
        if !note.grace {
            for open in open_slurs.values_mut() {
                if note_y < open.interior_min_y { open.interior_min_y = note_y; }
                if note_y > open.interior_max_y { open.interior_max_y = note_y; }
            }
        }

        if note.slurs.is_empty() { continue; }

        let mut sorted_events: Vec<&crate::model::SlurEvent> = note.slurs.iter().collect();
        sorted_events.sort_by(|a, b| {
            let order = |t: &str| if t == "stop" { 0 } else { 1 };
            order(&a.slur_type).cmp(&order(&b.slur_type))
        });

        for ev in &sorted_events {
            match ev.slur_type.as_str() {
                "start" => {
                    let effective_placement = ev.placement.clone().or_else(|| {
                        if multi_voice {
                            Some(if stem_up { "above" } else { "below" }.to_string())
                        } else {
                            None
                        }
                    });
                    open_slurs.insert(ev.number, SlurStart {
                        x: nx,
                        y: note_y,
                        stem_up,
                        placement: effective_placement,
                        staff_y,
                        interior_min_y: note_y,
                        interior_max_y: note_y,
                    });
                }
                "stop" => {
                    if let Some(start) = open_slurs.remove(&ev.number) {
                        // Skip rendering slurs between same-pitch notes —
                        // they look identical to ties but don't affect
                        // playback, which confuses users.
                        let same_pitch = (start.y - note_y).abs() < 0.5;
                        if !same_pitch {
                            render_slur(svg, &start, nx, note_y);
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Draw a slur between two note positions.
fn render_slur(
    svg: &mut SvgBuilder,
    start: &SlurStart,
    end_x: f64,
    end_y: f64,
) {
    let above = match start.placement.as_deref() {
        Some("above") => true,
        Some("below") => false,
        _ => !start.stem_up,
    };

    let y_dir = if above { -1.0 } else { 1.0 };

    let sx = start.x;
    let sy = start.y + y_dir * SLUR_NOTEHEAD_Y_OFFSET;
    let ex = end_x;
    let ey = end_y + y_dir * SLUR_NOTEHEAD_Y_OFFSET;

    let signed_dx = ex - sx;
    let dx = signed_dx.abs().max(1.0);
    let base_height = (dx * SLUR_HEIGHT_FACTOR).clamp(SLUR_MIN_HEIGHT, SLUR_MAX_HEIGHT);
    let mid_y = (sy + ey) / 2.0;

    // Lift the control points if interior notes protrude toward the slur side.
    // For a symmetric cubic bezier with cp_y = mid_y + y_dir * h, the curve's midpoint
    // reaches mid_y + 0.75 * y_dir * h, so solve for h to clear the extreme interior note.
    let needed_height = if above {
        let target_apex = start.interior_min_y - 9.0;
        ((mid_y - target_apex) / 0.75).max(base_height)
    } else {
        let target_apex = start.interior_max_y + 9.0;
        ((target_apex - mid_y) / 0.75).max(base_height)
    };
    let height = needed_height.min(SLUR_MAX_HEIGHT * 1.8);

    let cp1x = sx + signed_dx * 0.25;
    let cp1y = mid_y + y_dir * height;
    let cp2x = sx + signed_dx * 0.75;
    let cp2y = mid_y + y_dir * height;

    let ep_off = SLUR_ENDPOINT_THICKNESS * y_dir;
    let cp_off = SLUR_MID_THICKNESS * y_dir;

    let path = format!(
        "M{:.1},{:.1} C{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} L{:.1},{:.1} C{:.1},{:.1} {:.1},{:.1} {:.1},{:.1} Z",
        sx, sy,
        cp1x, cp1y,
        cp2x, cp2y,
        ex, ey,
        ex, ey + ep_off,
        cp2x, cp2y + cp_off,
        cp1x, cp1y + cp_off,
        sx, sy + ep_off,
    );

    svg.path(&path, SLUR_COLOR, "none", 0.0);
}

/// Collect and render slurs for jianpu: uses precomputed note x and top-y positions
/// (top-y already sits above digits and any high octave dots per GB/T 46845—2025 §7.10.6).
/// Tracks interior note heights and lifts slurs over ties (double slur, §7.10.2.2a).
pub(super) fn collect_and_render_slurs_for_measure_jianpu(
    svg: &mut SvgBuilder,
    measure: &Measure,
    staff_y: f64,
    staff_filter: Option<i32>,
    note_positions: &[f64],
    note_top_ys: &[f64],
    open_slurs: &mut std::collections::HashMap<i32, SlurStart>,
) {
    if measure.notes.is_empty()
        || note_positions.len() != measure.notes.len()
        || note_top_ys.len() != measure.notes.len()
    {
        return;
    }

    for (i, note) in measure.notes.iter().enumerate() {
        if let Some(sf) = staff_filter {
            if note.staff.unwrap_or(1) != sf { continue; }
        }
        if note.rest { continue; }

        let nx = note_positions[i];
        let has_tie = note.tie_start || note.tie_stop;
        let base_top = note_top_ys[i] - JIANPU_SLUR_TOP_PAD;
        let clearance_y = if has_tie { base_top - JIANPU_DOUBLE_SLUR_LIFT } else { base_top };

        // Record this note's upper extent (including high octave dots & ties) against open slurs.
        if !note.grace {
            for open in open_slurs.values_mut() {
                if clearance_y < open.interior_min_y {
                    open.interior_min_y = clearance_y;
                }
                if clearance_y > open.interior_max_y {
                    open.interior_max_y = clearance_y;
                }
            }
        }

        if note.slurs.is_empty() { continue; }

        let note_y = clearance_y;
        let mut sorted_events: Vec<&crate::model::SlurEvent> = note.slurs.iter().collect();
        sorted_events.sort_by(|a, b| {
            let order = |t: &str| if t == "stop" { 0 } else { 1 };
            order(&a.slur_type).cmp(&order(&b.slur_type))
        });

        for ev in &sorted_events {
            match ev.slur_type.as_str() {
                "start" => {
                    open_slurs.insert(ev.number, SlurStart {
                        x: nx,
                        y: note_y,
                        stem_up: false,
                        placement: Some("above".to_string()),
                        staff_y,
                        interior_min_y: note_y,
                        interior_max_y: note_y,
                    });
                }
                "stop" => {
                    if let Some(start) = open_slurs.remove(&ev.number) {
                        render_slur(svg, &start, nx, note_y);
                    }
                }
                _ => {}
            }
        }
    }
}

/// Draw continuation slurs for any still-open slurs at the end of a system.
pub(super) fn render_open_slur_continuations(
    svg: &mut SvgBuilder,
    open_slurs: &std::collections::HashMap<i32, SlurStart>,
    system_x_end: f64,
) {
    for (_, start) in open_slurs.iter() {
        let end_y = start.y;
        render_slur(svg, start, system_x_end, end_y);
    }
}
