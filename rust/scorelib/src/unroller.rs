//! Unroll a score by expanding repeats and navigation jumps into a linear
//! measure sequence.  This is the foundation for MIDI generation — we need
//! a flat, play-order list of measures before computing timestamps.
//!
//! Handles:
//! - Forward / backward repeat barlines
//! - Volta brackets (1st / 2nd / Nth endings)
//! - Verse-based repeat: |: … :| with no volta and no explicit `times`;
//!   repeat count is taken from the number of lyric verses (e.g. 4 or 5).
//!   All other repeat types take precedence; verse repeat applies only when
//!   there is no other repeat in place for that measure range.
//! - D.S. (dal segno) — jump to segno
//! - D.C. (da capo) — jump to beginning
//! - Fine — stop on D.S./D.C. pass (detected from `<sound fine>` or "Fine" text)
//! - To Coda / Coda — jump to coda section
//! - Senza ripetizione: repeats are NOT taken again after a D.S./D.C. jump

use crate::model::{Part, Score};

/// One entry in the unrolled (play-order) sequence.
#[derive(Debug, Clone)]
pub struct UnrolledMeasure {
    /// Index into `Part.measures` for the original measure data.
    pub original_index: usize,
}

/// Unroll a single part's measures into play order.
///
/// The algorithm walks through the measures linearly, following repeat
/// barlines (with volta handling), and navigation jumps (D.S., D.C.,
/// Coda, Fine).  Each part should be unrolled independently since they
/// share the same structure in standard MusicXML.
pub fn unroll(score: &Score, part_idx: usize) -> Vec<UnrolledMeasure> {
    let part = match score.parts.get(part_idx) {
        Some(p) => p,
        None => return Vec::new(),
    };
    let measures = &part.measures;
    if measures.is_empty() {
        return Vec::new();
    }

    // ── Pre-scan: locate segno, coda markers ────────────────────────
    let mut segno_index: Option<usize> = None;
    let mut coda_index: Option<usize> = None;

    for (i, m) in measures.iter().enumerate() {
        for dir in &m.directions {
            if dir.segno {
                segno_index = Some(i);
            }
            if dir.coda {
                coda_index = Some(i);
            }
        }
    }

    // ── Pre-scan: build volta (ending) map ──────────────────────────
    // Maps measure index → ending number string (e.g. "1", "2").
    let mut volta_map: std::collections::HashMap<usize, Vec<i32>> = std::collections::HashMap::new();
    let mut current_ending: Option<Vec<i32>> = None;
    for (i, m) in measures.iter().enumerate() {
        for bl in &m.barlines {
            if let Some(ref ending) = bl.ending {
                match ending.ending_type.as_str() {
                    "start" => {
                        let nums = parse_ending_numbers(&ending.number);
                        current_ending = Some(nums.clone());
                        volta_map.insert(i, nums);
                    }
                    "stop" | "discontinue" => {
                        if let Some(ref nums) = current_ending {
                            volta_map.entry(i).or_insert_with(|| nums.clone());
                        }
                        current_ending = None;
                    }
                    _ => {}
                }
            }
        }
        if let Some(ref nums) = current_ending {
            volta_map.entry(i).or_insert_with(|| nums.clone());
        }
    }

    // ── Pre-scan: compute max passes per repeat section ────────────
    // For each forward-repeat position, find the highest volta ending
    // number in its section.  This tells us how many passes to take.
    //
    // Key insight: if the highest-numbered ending *also* has a backward-repeat
    // barline, the convention is "play this ending, jump back, then do one
    // final pass that skips all ending brackets and continues forward."
    // In that case max_pass = highest_ending_number + 1.
    // If the last ending has NO backward repeat, max_pass = highest_ending_number
    // (that ending is the final pass; it falls through naturally).
    let mut section_max_passes: std::collections::HashMap<usize, i32> = std::collections::HashMap::new();
    {
        // Track whether the highest-numbered ending for each section also
        // carries a backward-repeat barline.
        let mut section_last_ending_has_backward: std::collections::HashMap<usize, bool> =
            std::collections::HashMap::new();

        let mut current_forward: usize = 0;
        for (i, m) in measures.iter().enumerate() {
            for bl in &m.barlines {
                if bl.location == "left" {
                    if let Some(ref rep) = bl.repeat {
                        if rep.direction == "forward" {
                            current_forward = i;
                        }
                    }
                }
            }
            if let Some(nums) = volta_map.get(&i) {
                let entry = section_max_passes.entry(current_forward).or_insert(2);
                let has_backward = m.barlines.iter().any(|bl| {
                    bl.location == "right"
                        && bl.repeat.as_ref().map_or(false, |r| r.direction == "backward")
                });
                for &n in nums {
                    if n > *entry {
                        *entry = n;
                        section_last_ending_has_backward.insert(current_forward, has_backward);
                    } else if n == *entry && has_backward {
                        section_last_ending_has_backward.insert(current_forward, true);
                    }
                }
            }
        }
    }

    // ── Pre-scan: verse-based repeat (|: … :| with no volta, no times) ─
    // For classic hymns with multiple lyric verses, the repeat count may be
    // implied by the number of verses. Apply only when the section has no
    // volta and no explicit repeat times (other repeats take precedence).
    {
        let verse_count = max_verse_count(part);
        for (i, m) in measures.iter().enumerate() {
            let has_forward = m.barlines.iter().any(|bl| {
                bl.location == "left"
                    && bl.repeat.as_ref().map_or(false, |r| r.direction == "forward")
            });
            if !has_forward {
                continue;
            }
            // Find the closing backward repeat for this section (first on or after i).
            let backward_measure = (i..measures.len()).find(|&j| {
                measures[j].barlines.iter().any(|bl| {
                    bl.location == "right"
                        && bl.repeat.as_ref().map_or(false, |r| r.direction == "backward")
                })
            });
            let Some(j) = backward_measure else { continue };
            // Section [i, j]: only use verse count when no other repeat applies.
            let section_has_volta = (i..=j).any(|idx| volta_map.contains_key(&idx));
            if section_has_volta {
                continue;
            }
            let backward_times = measures[j].barlines.iter().find_map(|bl| {
                if bl.location == "right" {
                    bl.repeat.as_ref().and_then(|r| r.times)
                } else {
                    None
                }
            });
            if backward_times.is_some() {
                continue;
            }
            // No volta, no explicit times → use verse-based repeat count.
            section_max_passes
                .entry(i)
                .or_insert((2).max(verse_count));
        }
    }

    // ── Walk: expand into play order ────────────────────────────────
    let mut result: Vec<UnrolledMeasure> = Vec::new();
    let mut pos: usize = 0;
    let mut repeat_start: usize = 0;
    let mut repeat_pass: i32 = 1; // 1-based pass counter (1st, 2nd, 3rd, …)
    let mut jump_taken = false;
    // Safety limit: generous enough for scores with many volta endings.
    // A section with N endings iterates ~N × section_length times.
    // Use 50× raw measure count to handle up to ~50 endings comfortably.
    let max_iterations = measures.len() * 50;
    let mut iterations = 0;

    while pos < measures.len() {
        iterations += 1;
        if iterations > max_iterations {
            eprintln!(
                "[scorelib] WARNING: unroller hit safety limit ({} iterations) — \
                 output may be truncated. Raw measures: {}, unrolled so far: {}",
                max_iterations, measures.len(), result.len()
            );
            break;
        }

        let m = &measures[pos];

        // Check for forward repeat barline (left barline).
        // Only update repeat_start on the very first encounter (pass 1);
        // on subsequent passes we're jumping back here, so don't reset.
        for bl in &m.barlines {
            if bl.location == "left" {
                if let Some(ref rep) = bl.repeat {
                    if rep.direction == "forward" && repeat_pass == 1 {
                        repeat_start = pos;
                    }
                }
            }
        }

        // Check volta: if this measure has an ending number and we're
        // on a repeat pass that doesn't match, skip it.
        if let Some(nums) = volta_map.get(&pos) {
            if !nums.contains(&repeat_pass) {
                pos += 1;
                // Mirror the section-exit reset check from the bottom of the
                // loop.  On an extra pass enabled by the `times` attribute,
                // every volta ending is skipped, so `continue` below would
                // bypass the main reset and leave `repeat_pass` elevated,
                // corrupting any later repeat sections.  We apply the same
                // condition: the measure we just skipped had a backward repeat
                // AND the next position is outside the volta section.
                if repeat_pass > 1 {
                    let prev_had_backward =
                        measures.get(pos.wrapping_sub(1)).map_or(false, |pm| {
                            pm.barlines.iter().any(|bl| {
                                bl.location == "right"
                                    && bl
                                        .repeat
                                        .as_ref()
                                        .map_or(false, |r| r.direction == "backward")
                            })
                        });
                    if prev_had_backward && !volta_map.contains_key(&pos) {
                        repeat_pass = 1;
                        repeat_start = pos;
                    }
                }
                continue;
            }
        }

        // Check for Fine — stop if we've already taken a D.S./D.C. jump
        // and this measure has a Fine marker.
        if jump_taken && measure_has_fine(m) {
            // Emit this measure, then stop
            result.push(UnrolledMeasure { original_index: pos });
            break;
        }

        // Check for "To Coda" (when we've already taken a D.S./D.C. jump)
        if jump_taken {
            let mut goto_coda = false;
            for dir in &m.directions {
                if dir.sound_tocoda {
                    if let Some(coda_idx) = coda_index {
                        pos = coda_idx;
                        jump_taken = false; // reset so we don't loop
                        goto_coda = true;
                        break;
                    }
                }
            }
            if goto_coda {
                continue; // restart outer while loop at coda position
            }
        }

        // Emit this measure
        result.push(UnrolledMeasure { original_index: pos });

        // Check for backward repeat barline (right barline).
        // SENZA RIPETIZIONE: after a D.S./D.C. jump, repeats are NOT taken.
        let mut took_repeat = false;
        if !jump_taken {
            for bl in &m.barlines {
                if bl.location == "right" {
                    if let Some(ref rep) = bl.repeat {
                        if rep.direction == "backward" {
                            // Determine how many total passes this section needs.
                            // Use the highest of: volta-derived max, the repeat's
                            // `times` attribute, and the default of 2.
                            let volta_max = section_max_passes
                                .get(&repeat_start)
                                .copied()
                                .unwrap_or(2);
                            let max_pass = volta_max.max(rep.times.unwrap_or(2));
                            if repeat_pass < max_pass {
                                repeat_pass += 1;
                                pos = repeat_start;
                                took_repeat = true;
                                break;
                            }
                            // Last pass done — fall through to continue forward.
                        }
                    }
                }
            }
        }
        if took_repeat {
            continue;
        }

        // Check for D.S. / D.C. jumps (in directions)
        if !jump_taken {
            let mut jumped = false;
            for dir in &m.directions {
                if dir.sound_dalsegno {
                    if let Some(segno_idx) = segno_index {
                        pos = segno_idx;
                        jump_taken = true;
                        repeat_pass = 1;
                        jumped = true;
                        break;
                    }
                }
                if dir.sound_dacapo {
                    pos = 0;
                    jump_taken = true;
                    repeat_pass = 1;
                    jumped = true;
                    break;
                }
            }
            if jumped {
                continue;
            }
        }

        pos += 1;
        // Reset repeat pass when we've finished all passes and move past
        // the last volta bracket in a repeat section.
        if repeat_pass > 1 {
            let prev_had_backward = measures.get(pos.wrapping_sub(1)).map_or(false, |pm| {
                pm.barlines.iter().any(|bl| {
                    bl.location == "right"
                        && bl.repeat.as_ref().map_or(false, |r| r.direction == "backward")
                })
            });
            if prev_had_backward && !volta_map.contains_key(&pos) {
                repeat_pass = 1;
                // Reset repeat_start so any future backward repeat without
                // an explicit forward repeat goes back to this position
                // (not to the previous section's forward repeat).
                repeat_start = pos;
            }
        }
    }

    result
}

/// Check if a measure contains a Fine marker, either via `<sound fine="yes">`
/// or via "Fine" in direction words text (excluding "D.S. al Fine" / "D.C. al Fine").
fn measure_has_fine(m: &crate::model::Measure) -> bool {
    m.directions.iter().any(|dir| {
        if dir.sound_fine {
            return true;
        }
        // Fallback: "Fine" in words text (case-insensitive), but skip
        // "D.S. al Fine" / "D.C. al Fine" which are jump instructions.
        if let Some(ref w) = dir.words {
            let lower = w.to_lowercase();
            if lower.contains("fine") && !lower.contains("d.s.") && !lower.contains("d.c.") {
                return true;
            }
        }
        false
    })
}

/// Maximum lyric verse number in a part (e.g. 4 if there are verses 1–4).
/// Returns at least 1 so that verse-based repeat count is at least 2 when used.
fn max_verse_count(part: &Part) -> i32 {
    let mut max_verse = 0;
    for m in &part.measures {
        for n in &m.notes {
            for ly in &n.lyrics {
                max_verse = max_verse.max(ly.number);
            }
        }
    }
    max_verse.max(1)
}

/// Parse ending number string like "1", "2", "1, 2", or "1-3" into a vec of ints.
/// Supports comma-separated values and dash-separated ranges (e.g. "1-3" → [1,2,3]).
fn parse_ending_numbers(s: &str) -> Vec<i32> {
    let mut result = Vec::new();
    for part in s.split(|c: char| c == ',' || c == ' ') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        // Check for range notation like "1-3"
        if let Some(dash_pos) = part.find('-') {
            // Only treat as range if dash is not at start (negative number)
            if dash_pos > 0 {
                if let (Ok(start), Ok(end)) = (
                    part[..dash_pos].parse::<i32>(),
                    part[dash_pos + 1..].parse::<i32>(),
                ) {
                    // Cap range expansion to prevent OOM from malicious input
                    // (e.g. "1-100000000"). No real score needs >20 volta endings.
                    let capped_end = end.min(start.saturating_add(20));
                    for n in start..=capped_end {
                        result.push(n);
                    }
                    continue;
                }
            }
        }
        if let Ok(n) = part.parse::<i32>() {
            result.push(n);
        }
    }
    // If nothing parsed successfully, default to [1] so the measure
    // is at least reachable on the first pass.
    if result.is_empty() && !s.trim().is_empty() {
        result.push(1);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Attributes, Barline, Key, Lyric, Measure, Note, Part, Pitch, Repeat, Score, TimeSignature};
    use crate::parse_file;

    /// Build a minimal part with N measures, optional |: at start_idx and :| at end_idx (no times),
    /// and lyrics with verse numbers 1..=num_verses on the first note of the first measure.
    fn make_verse_repeat_part(
        num_measures: usize,
        start_idx: usize,
        end_idx: usize,
        num_verses: i32,
        backward_times: Option<i32>,
    ) -> Part {
        let mut measures = Vec::with_capacity(num_measures);
        for i in 0..num_measures {
            let mut barlines = vec![];
            if i == start_idx {
                barlines.push(Barline {
                    location: "left".into(),
                    bar_style: None,
                    repeat: Some(Repeat { direction: "forward".into(), times: None }),
                    ending: None,
                });
            }
            if i == end_idx {
                barlines.push(Barline {
                    location: "right".into(),
                    bar_style: None,
                    repeat: Some(Repeat {
                        direction: "backward".into(),
                        times: backward_times,
                    }),
                    ending: None,
                });
            }
            let lyrics = if i == 0 && num_verses > 0 {
                (1..=num_verses)
                    .map(|n| Lyric {
                        number: n,
                        text: format!("verse{}", n),
                        syllabic: Some("single".into()),
                        font_family: None,
                    })
                    .collect()
            } else {
                vec![]
            };
            measures.push(Measure {
                number: (i + 1) as i32,
                implicit: false,
                width: None,
                attributes: if i == 0 {
                    Some(Attributes {
                        divisions: Some(2),
                        key: Some(Key { fifths: 0, mode: Some("major".into()) }),
                        time: Some(TimeSignature { beats: 4, beat_type: 4 }),
                        clefs: vec![],
                        transpose: None,
                        staves: None,
                    })
                } else {
                    None
                },
                notes: vec![Note {
                    pitch: Some(Pitch {
                        step: "C".into(),
                        alter: None,
                        octave: 4,
                    }),
                    duration: 2,
                    voice: Some(1),
                    note_type: Some("quarter".into()),
                    stem: None,
                    beams: vec![],
                    rest: false,
                    measure_rest: false,
                    chord: false,
                    dot: false,
                    accidental: None,
                    grace: false,
                    grace_slash: false,
                    staff: Some(1),
                    tie_start: false,
                    tie_stop: false,
                    time_modification: None,
                    tuplet_start: false,
                    tuplet_stop: false,
                    default_x: None,
                    default_y: None,
                    lyrics,
                    slurs: vec![],
                    onset: None,
                }],
                harmonies: vec![],
                barlines,
                directions: vec![],
                new_system: false,
                new_page: false,
            });
        }
        Part {
            id: "P1".into(),
            name: "Voice".into(),
            abbreviation: None,
            instrument_name: None,
            midi_program: None,
            midi_channel: None,
            measures,
        }
    }

    #[test]
    fn unroll_verse_repeat_uses_lyric_verse_count() {
        // |: 2 measures :| with 4 verses, no volta, no times → play 4 times → 8 measures
        let part = make_verse_repeat_part(2, 0, 1, 4, None);
        let score = Score {
            title: None,
            title_style: None,
            subtitle: None,
            subtitle_style: None,
            composer: None,
            composer_style: None,
            arranger: None,
            version: None,
            software: None,
            defaults: None,
            parts: vec![part],
            transposed_by: 0,
        };
        let unrolled = unroll(&score, 0);
        let raw = score.parts[0].measures.len();
        assert_eq!(
            unrolled.len(),
            8,
            "Verse repeat: 2 measures × 4 verses = 8 unrolled; got {} (raw {})",
            unrolled.len(),
            raw
        );
    }

    #[test]
    fn unroll_verse_repeat_explicit_times_takes_precedence() {
        // Same |: 2 measures :| but times=3 → play 3 times, not verse count
        let part = make_verse_repeat_part(2, 0, 1, 4, Some(3));
        let score = Score {
            title: None,
            title_style: None,
            subtitle: None,
            subtitle_style: None,
            composer: None,
            composer_style: None,
            arranger: None,
            version: None,
            software: None,
            defaults: None,
            parts: vec![part],
            transposed_by: 0,
        };
        let unrolled = unroll(&score, 0);
        assert_eq!(
            unrolled.len(),
            6,
            "Explicit times=3: 2 measures × 3 = 6 unrolled; got {}",
            unrolled.len()
        );
    }

    #[test]
    fn unroll_verse_repeat_no_lyrics_defaults_to_two_passes() {
        // |: 2 measures :| with no lyrics (max verse 1) → max(2,1)=2 passes → 4 measures
        let part = make_verse_repeat_part(2, 0, 1, 0, None);
        let score = Score {
            title: None,
            title_style: None,
            subtitle: None,
            subtitle_style: None,
            composer: None,
            composer_style: None,
            arranger: None,
            version: None,
            software: None,
            defaults: None,
            parts: vec![part],
            transposed_by: 0,
        };
        let unrolled = unroll(&score, 0);
        assert_eq!(
            unrolled.len(),
            4,
            "No lyrics: 2 measures × 2 default passes = 4 unrolled; got {}",
            unrolled.len()
        );
    }

    #[test]
    fn unroll_verse_repeat_five_verses() {
        // Classic hymn: 3 measures between |: and :|, 5 verses → 15 unrolled
        let part = make_verse_repeat_part(3, 0, 2, 5, None);
        let score = Score {
            title: None,
            title_style: None,
            subtitle: None,
            subtitle_style: None,
            composer: None,
            composer_style: None,
            arranger: None,
            version: None,
            software: None,
            defaults: None,
            parts: vec![part],
            transposed_by: 0,
        };
        let unrolled = unroll(&score, 0);
        assert_eq!(
            unrolled.len(),
            15,
            "5 verses × 3 measures = 15 unrolled; got {}",
            unrolled.len()
        );
    }

    #[test]
    fn unroll_asa_branca_has_repeats() {
        let score = parse_file("../../sheetmusic/auld-lang-syne.musicxml").unwrap();
        let unrolled = unroll(&score, 0);
        let raw_count = score.parts[0].measures.len();
        assert!(
            unrolled.len() > raw_count,
            "Unrolled length {} should be > raw measure count {}",
            unrolled.len(), raw_count
        );
        println!("asa-branca: {} raw measures → {} unrolled measures", raw_count, unrolled.len());
    }

    #[test]
    fn unroll_tongnian_has_multiple_endings() {
        let score = parse_file("../../sheetmusic/茉莉花.mxl").unwrap();
        let unrolled = unroll(&score, 0);
        let raw_count = score.parts[0].measures.len();

        // 童年 has:
        //   - Intro (2 measures, repeated once = 4)
        //   - Body gap (4 measures)
        //   - Main section: 6 endings ALL with backward repeat → 6 total plays
        //     6 body plays × 16 measures + 6 ending measures = 102
        //   - Bridge (1 measure)
        //   - Chorus (3 body + 1 ending) × 2 volta endings = 8
        //   - Coda (6 measures)
        // Total: 4 + 4 + 102 + 1 + 8 + 6 = 125
        assert!(
            unrolled.len() > raw_count,
            "Unrolled length {} should be > raw measure count {} (multiple endings)",
            unrolled.len(), raw_count
        );
        println!("童年: {} raw measures → {} unrolled measures", raw_count, unrolled.len());
    }

    #[test]
    fn unroll_blue_bag_folly_has_ds_al_fine() {
        let score = parse_file("../../sheetmusic/greensleeves.musicxml").unwrap();
        let unrolled = unroll(&score, 0);
        let raw_count = score.parts[0].measures.len();
        assert!(
            unrolled.len() > raw_count,
            "Unrolled length {} should be > raw measure count {} (D.S. al Fine)",
            unrolled.len(), raw_count
        );
        println!("blue-bag-folly: {} raw measures → {} unrolled measures", raw_count, unrolled.len());
    }
}
