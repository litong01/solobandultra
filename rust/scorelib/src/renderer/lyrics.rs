//! Lyrics rendering and OSMD-inspired lyrics spacing.

use crate::model::*;
use super::constants::*;
use super::svg_builder::SvgBuilder;
use super::beat_map::compute_note_beat_times;

/// The app-bundled Latin serif font used for titles/headers.
/// The app layer must register this via `@font-face` in its WebView HTML.
pub(super) const LATIN_FONT_STACK: &str = "Edwin, Georgia, serif";

/// Regular-weight Latin serif stack for lyrics (avoids falling back to bundled Edwin-Bold
/// when Edwin-Regular is not present, matching MuseScore's regular-weight lyrics).
pub(super) const LYRICS_LATIN_FONT_STACK: &str = "Georgia, 'Times New Roman', serif";

/// The CJK font stack used for all Chinese/Japanese/Korean text.
/// Prefers Kaiti / Songti (traditional music-engraving look on Apple platforms), then the
/// system PingFang SC on iOS/macOS devices without Kaiti/Songti, and finally the app-bundled
/// "Noto Sans CJK" (NotoSansCJK-Regular.ttc via @font-face) on Android and other platforms.
/// PingFang must precede the bundled Noto so iOS uses its system font instead of Noto.
pub(super) const CJK_FONT_STACK: &str =
    "Kaiti SC, Kaiti TC, KaiTi, STKaiti, Songti SC, Songti TC, PingFang SC, Noto Sans CJK, Noto Sans CJK SC, serif";

/// Returns true if `text` contains any character that should use the CJK font (Noto Sans CJK):
/// Chinese (ideographs), Japanese (Kanji, Hiragana, Katakana), or Korean (Hangul).
pub(super) fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(c,
            '\u{4E00}'..='\u{9FFF}'     // CJK Unified Ideographs (Chinese, Kanji, Hanja)
            | '\u{3400}'..='\u{4DBF}'   // CJK Extension A
            | '\u{F900}'..='\u{FAFF}'   // CJK Compatibility Ideographs
            | '\u{3000}'..='\u{303F}'   // CJK Symbols and Punctuation
            | '\u{3040}'..='\u{309F}'   // Hiragana
            | '\u{30A0}'..='\u{30FF}'   // Katakana
            | '\u{AC00}'..='\u{D7A3}'   // Hangul Syllables
            | '\u{1100}'..='\u{11FF}'   // Hangul Jamo
            | '\u{3130}'..='\u{318F}'   // Hangul Compatibility Jamo
            | '\u{FF00}'..='\u{FFEF}'   // Halfwidth/Fullwidth Forms
        )
    })
}

/// Choose the correct font stack for a piece of text:
/// Noto Sans CJK (then fallbacks) for CJK, Edwin for everything else.
pub(super) fn font_for_text(text: &str) -> &'static str {
    if has_cjk(text) { CJK_FONT_STACK } else { LATIN_FONT_STACK }
}

// ── Lyrics constants ────────────────────────────────────────────────

pub(super) const LYRICS_COLOR: &str = "#000000";
pub(super) const LYRICS_FONT_SIZE: f64 = 11.5;
pub(super) const LYRICS_FONT_SIZE_CJK: f64 = 15.0;
pub(super) const LYRICS_PAD_BELOW: f64 = 15.0;
pub(super) const LYRICS_LINE_HEIGHT: f64 = 16.0;
/// Line height between lyric verses when using CJK font (larger font needs more vertical space).
pub(super) const LYRICS_LINE_HEIGHT_CJK: f64 = 20.0;
pub(super) const LYRICS_MIN_Y_BELOW_STAFF: f64 = 50.0;
/// When lyrics are positioned from note (e.g. jianpu), vertical distance below the note to the lyric baseline.
pub(super) const LYRICS_BELOW_NOTE_OFFSET: f64 = 28.0;
pub(super) const DIRECTION_WORDS_HEIGHT: f64 = 18.0;
pub(super) const DIRECTION_WORDS_LINE_HEIGHT: f64 = 15.0;

// ── OSMD-inspired lyrics spacing constants ──────────────────────────

const LYRICS_CHAR_WIDTH_FACTOR: f64 = 0.60;
pub(super) const LYRICS_MIN_GAP: f64 = 6.0;
pub(super) const LYRICS_DASH_EXTRA_GAP: f64 = 8.0;
/// Do not allow lyrics to spill past the right barline into the next measure.
pub(super) const LYRICS_OVERLAP_INTO_NEXT_MEASURE: f64 = 0.0;
pub(super) const MAX_LYRICS_ELONGATION_FACTOR: f64 = 2.5;

// ── Text width helpers ──────────────────────────────────────────────

/// Estimate the rendered width of a text string in pixels for a given font size.
///
/// Latin characters average ~55% of the em width.
/// CJK characters (ideographs, Hiragana, Katakana, Hangul) are full-width: 1.0em.
pub(super) fn estimate_text_width(text: &str, font_size: f64) -> f64 {
    text.chars().map(|c| {
        let factor = if matches!(c,
            '\u{4E00}'..='\u{9FFF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{3000}'..='\u{303F}'
            | '\u{3040}'..='\u{309F}'   // Hiragana
            | '\u{30A0}'..='\u{30FF}'   // Katakana
            | '\u{AC00}'..='\u{D7A3}'   // Hangul Syllables
            | '\u{1100}'..='\u{11FF}'   // Hangul Jamo
            | '\u{3130}'..='\u{318F}'   // Hangul Compatibility Jamo
            | '\u{FF00}'..='\u{FFEF}'
        ) { 1.0 } else { LYRICS_CHAR_WIDTH_FACTOR };
        font_size * factor
    }).sum()
}

// ── LyricEvent ──────────────────────────────────────────────────────

/// Metadata about a lyric event at a specific beat.
#[derive(Clone, Debug)]
pub(super) struct LyricEvent {
    pub(super) beat_time: f64,
    pub(super) text_width: f64,
    /// True if this syllable is "begin" or "middle" (dash follows).
    pub(super) has_dash: bool,
    /// True if this is the last lyric-bearing beat in the measure.
    pub(super) is_last: bool,
}

/// Collect per-beat lyric events for a single measure across the selected parts and staves.
pub(super) fn collect_lyric_events(
    parts: &[Part],
    parts_with_staves: &[(usize, Vec<usize>)],
    mi: usize,
    divisions_map: &[i32],
) -> Vec<LyricEvent> {
    let mut events: Vec<LyricEvent> = Vec::new();

    for (pidx, staff_nums) in parts_with_staves {
        let Some(part) = parts.get(*pidx) else { continue; };
        if mi >= part.measures.len() { continue; }
        let divisions = divisions_map.get(*pidx).copied().unwrap_or(1).max(1);
        let measure = &part.measures[mi];
        let beat_times = compute_note_beat_times(&measure.notes, divisions);

        for (i, note) in measure.notes.iter().enumerate() {
            if note.lyrics.is_empty() { continue; }
            let st = note.staff.unwrap_or(1).max(1) as usize;
            if !staff_nums.is_empty() && !staff_nums.contains(&st) { continue; }
            let w = note.lyrics.iter()
                .map(|l| {
                    let sz = if has_cjk(&l.text) { LYRICS_FONT_SIZE_CJK } else { LYRICS_FONT_SIZE };
                    estimate_text_width(&l.text, sz)
                })
                .fold(0.0f64, f64::max);
            if w <= 0.0 { continue; }
            let has_dash = note.lyrics.iter().any(|l| {
                matches!(l.syllabic.as_deref(), Some("begin") | Some("middle"))
            });
            events.push(LyricEvent {
                beat_time: beat_times.get(i).copied().unwrap_or(0.0),
                text_width: w,
                has_dash,
                is_last: false,
            });
        }
    }

    if events.is_empty() { return vec![]; }

    events.sort_by(|a, b| a.beat_time.total_cmp(&b.beat_time));
    let mut merged: Vec<LyricEvent> = Vec::new();
    for ev in &events {
        if let Some(last) = merged.last_mut() {
            if (last.beat_time - ev.beat_time).abs() < 0.001 {
                last.text_width = last.text_width.max(ev.text_width);
                last.has_dash = last.has_dash || ev.has_dash;
                continue;
            }
        }
        merged.push(ev.clone());
    }

    if let Some(last) = merged.last_mut() {
        last.is_last = true;
    }

    merged
}

/// Compute the minimum spacing required between two consecutive lyric events.
pub(super) fn lyric_pair_min_spacing(left: &LyricEvent, right: &LyricEvent) -> f64 {
    let gap = if left.has_dash {
        LYRICS_MIN_GAP + LYRICS_DASH_EXTRA_GAP
    } else {
        LYRICS_MIN_GAP
    };
    let right_half = if right.is_last {
        (right.text_width / 2.0 - LYRICS_OVERLAP_INTO_NEXT_MEASURE).max(0.0)
    } else {
        right.text_width / 2.0
    };
    left.text_width / 2.0 + gap + right_half
}

/// Compute the minimum measure width needed to accommodate lyrics on the selected staves.
pub(super) fn lyrics_min_measure_width(
    parts: &[Part],
    parts_with_staves: &[(usize, Vec<usize>)],
    mi: usize,
    divisions_map: &[i32],
    beat_based_width: f64,
) -> f64 {
    let events = collect_lyric_events(parts, parts_with_staves, mi, divisions_map);
    if events.is_empty() { return 0.0; }

    let mut total = 0.0;
    for i in 0..events.len() {
        if i == 0 {
            // Left half of the first syllable (clearance from left barline)
            total += events[i].text_width / 2.0;
        }
        if i > 0 {
            // Center-to-center distance from event[i-1] to event[i]
            total += lyric_pair_min_spacing(&events[i - 1], &events[i]);
        }
    }
    // Right half of the last syllable (clearance to right barline)
    if let Some(last) = events.last() {
        total += last.text_width / 2.0;
    }
    // Left + right barline clearance (5px each side) plus small safety buffer
    total += 16.0;

    let cap = beat_based_width * MAX_LYRICS_ELONGATION_FACTOR;
    total.min(cap)
}

/// Compute the lowest y-coordinate of rendered notes/stems in a measure.
pub(super) fn measure_lowest_note_y(
    measure: &Measure,
    staff_y: f64,
    clef: Option<&Clef>,
    transpose_octave: i32,
    staff_filter: Option<i32>,
) -> f64 {
    use super::beat_map::pitch_to_staff_y;

    let mut lowest = staff_y + STAFF_HEIGHT;
    for note in &measure.notes {
        if note.rest || note.grace { continue; }
        if let Some(sf) = staff_filter {
            if note.staff.unwrap_or(1) != sf { continue; }
        }
        if let Some(ref pitch) = note.pitch {
            let note_y = staff_y + pitch_to_staff_y(pitch, clef, transpose_octave);
            let bottom = note_y + NOTEHEAD_RY;
            if bottom > lowest { lowest = bottom; }
            let is_whole = note.note_type.as_deref() == Some("whole");
            if !is_whole {
                let stem_down = match note.stem.as_deref() {
                    Some("down") => true,
                    Some("up") => false,
                    _ => note_y <= staff_y + 20.0 + 0.1,
                };
                if stem_down {
                    let stem_bottom = note_y + STEM_LENGTH;
                    if stem_bottom > lowest { lowest = stem_bottom; }
                }
            }
        }
    }
    lowest
}

/// Compute the highest (minimum) y-coordinate of rendered notes/stems in a measure.
pub(super) fn measure_highest_note_y(
    measure: &Measure,
    staff_y: f64,
    clef: Option<&Clef>,
    transpose_octave: i32,
    staff_filter: Option<i32>,
) -> f64 {
    use super::beat_map::pitch_to_staff_y;

    let mut highest = staff_y;
    for note in &measure.notes {
        if note.rest || note.grace { continue; }
        if let Some(sf) = staff_filter {
            if note.staff.unwrap_or(1) != sf { continue; }
        }
        if let Some(ref pitch) = note.pitch {
            let note_y = staff_y + pitch_to_staff_y(pitch, clef, transpose_octave);
            let top = note_y - NOTEHEAD_RY;
            if top < highest { highest = top; }
            let is_whole = note.note_type.as_deref() == Some("whole");
            if !is_whole {
                let stem_up = match note.stem.as_deref() {
                    Some("up") => true,
                    Some("down") => false,
                    _ => note_y > staff_y + 20.0 + 0.1,
                };
                if stem_up {
                    let stem_top = note_y - STEM_LENGTH;
                    if stem_top < highest { highest = stem_top; }
                }
            }
        }
    }
    highest
}

/// Lyric lines for one part (one singer block) within one system.
///
/// Each voice in the part gets its own block of lines, stacked in (staff, voice) order.
/// Only verse numbers that actually appear in this system are assigned lines (dense indexing),
/// so a system with only verse 2 or verses 1 & 3 never leaves blank lines. A syllable that an
/// earlier voice already prints at the same beat with the same verse and text is skipped,
/// so shared words are printed once, as in printed hymnals.
#[derive(Clone, Debug, Default)]
pub(super) struct PartLyricPlan {
    /// ((staff, voice), verse_number) -> dense 0-based line index within that staff's lyric block.
    pub(super) lane_verse_line: std::collections::HashMap<((i32, i32), i32), usize>,
    /// Number of lyric lines belonging to each 1-based staff number.
    pub(super) staff_total_lines: std::collections::HashMap<i32, usize>,
    /// Lyrics not printed because an earlier voice already prints them: (measure_idx, note_idx, lyric_idx).
    pub(super) skipped: std::collections::HashSet<(usize, usize, usize)>,
    /// Vertical distance between lyric lines for this part.
    pub(super) line_height: f64,
}

impl PartLyricPlan {
    pub(super) fn staff_lines(&self, staff_num: i32) -> usize {
        self.staff_total_lines.get(&staff_num).copied().unwrap_or(0)
    }
}

/// Plan the lyric lines for one part across the given measures (indices into `part.measures`),
/// considering only notes on `staff_nums` (1-based) so unselected staves cannot hide lyrics on selected staves.
pub(super) fn plan_part_lyrics(
    part: &Part,
    staff_nums: &[usize],
    measure_idxs: &[usize],
    divisions: i32,
) -> PartLyricPlan {
    use std::collections::{HashMap, HashSet};

    /// A single syllable that might be printed.
    struct Entry {
        lane: (i32, i32),
        mi: usize,
        ni: usize,
        li: usize,
        number: i32,
        /// Identity of the printed syllable: (measure, beat, verse, text). Equal keys print once.
        key: (usize, i64, i32, String),
    }

    let mut idxs: Vec<usize> = measure_idxs.to_vec();
    idxs.sort_unstable();
    idxs.dedup();

    let mut entries: Vec<Entry> = Vec::new();
    let mut any_cjk = false;
    for &mi in &idxs {
        if mi >= part.measures.len() { continue; }
        let measure = &part.measures[mi];
        let beat_times = compute_note_beat_times(&measure.notes, divisions.max(1));
        for (ni, note) in measure.notes.iter().enumerate() {
            if note.lyrics.is_empty() { continue; }
            let st = note.staff.unwrap_or(1);
            if !staff_nums.is_empty() && !staff_nums.contains(&(st as usize)) { continue; }
            let lane = (st, note.voice.unwrap_or(1));
            let beat = beat_times.get(ni).copied().unwrap_or(0.0);
            let beat_key = (beat * 1000.0).round() as i64;
            for (li, lyric) in note.lyrics.iter().enumerate() {
                if has_cjk(&lyric.text) { any_cjk = true; }
                let number = lyric.number.max(1);
                entries.push(Entry {
                    lane,
                    mi,
                    ni,
                    li,
                    number,
                    key: (mi, beat_key, number, lyric.text.clone()),
                });
            }
        }
    }

    let mut lanes: Vec<(i32, i32)> = entries.iter().map(|e| e.lane).collect();
    lanes.sort_unstable();
    lanes.dedup();

    // Walk voices in (staff, voice) order; the first voice to print a syllable owns it.
    let mut owner: HashMap<(usize, i64, i32, String), (i32, i32)> = HashMap::new();
    let mut skipped: HashSet<(usize, usize, usize)> = HashSet::new();
    let mut lane_verses: HashMap<(i32, i32), std::collections::BTreeSet<i32>> = HashMap::new();
    for lane in &lanes {
        for e in entries.iter().filter(|e| e.lane == *lane) {
            let owned_by_other = matches!(owner.get(&e.key), Some(o) if o != lane);
            if owned_by_other {
                skipped.insert((e.mi, e.ni, e.li));
            } else {
                owner.entry(e.key.clone()).or_insert(*lane);
                lane_verses.entry(*lane).or_default().insert(e.number);
            }
        }
    }

    let mut lane_verse_line: HashMap<((i32, i32), i32), usize> = HashMap::new();
    let mut staff_total_lines: HashMap<i32, usize> = HashMap::new();
    for lane in &lanes {
        if let Some(verses) = lane_verses.get(lane) {
            let staff_next = staff_total_lines.entry(lane.0).or_insert(0);
            for &verse_num in verses {
                lane_verse_line.insert((*lane, verse_num), *staff_next);
                *staff_next += 1;
            }
        }
    }

    PartLyricPlan {
        lane_verse_line,
        staff_total_lines,
        skipped,
        line_height: if any_cjk { LYRICS_LINE_HEIGHT_CJK } else { LYRICS_LINE_HEIGHT },
    }
}

/// When `note_y_positions` is `Some`, lyrics are placed under each note (same x as note, y = note_y + offset).
/// Otherwise use `lyrics_base_y` + verse offset (staff/system baseline).
///
/// When `plan` is `Some((plan, measure_idx))`, each syllable is placed in its voice's own lines
/// from the part's lyric plan, and syllables the plan marks as shared are not drawn.
pub(super) fn render_lyrics(
    svg: &mut SvgBuilder,
    measure: &Measure,
    note_positions: &[f64],
    lyrics_base_y: f64,
    staff_filter: Option<i32>,
    note_y_positions: Option<&[f64]>,
    plan: Option<(&PartLyricPlan, usize)>,
    measure_right_x: f64,
) {
    for (i, note) in measure.notes.iter().enumerate() {
        if let Some(sf) = staff_filter {
            if note.staff.unwrap_or(1) != sf { continue; }
        }
        if i >= note_positions.len() { break; }
        let center_x = note_positions[i];

        let ly = if let Some(ys) = note_y_positions {
            if i >= ys.len() { lyrics_base_y } else { ys[i] + LYRICS_BELOW_NOTE_OFFSET }
        } else {
            lyrics_base_y
        };

        let line_height = if let Some((p, _)) = plan {
            p.line_height
        } else if measure.notes.iter().flat_map(|n| &n.lyrics).any(|l| has_cjk(&l.text)) {
            LYRICS_LINE_HEIGHT_CJK
        } else {
            LYRICS_LINE_HEIGHT
        };

        for (li, lyric) in note.lyrics.iter().enumerate() {
            // Verse offset: dense line index from the part's lyric plan (no blank lines for
            // missing verse numbers), or by verse number alone when unplanned.
            let verse_offset = if let Some((p, mi)) = plan {
                if p.skipped.contains(&(mi, i, li)) { continue; }
                let line = p.lane_verse_line
                    .get(&((note.staff.unwrap_or(1), note.voice.unwrap_or(1)), lyric.number.max(1)))
                    .copied()
                    .unwrap_or(0);
                line as f64 * line_height
            } else {
                (lyric.number.max(1) - 1) as f64 * line_height
            };
            let lyric_y = ly + verse_offset;

            let is_cjk = has_cjk(&lyric.text);
            let family = if is_cjk { CJK_FONT_STACK } else { LYRICS_LATIN_FONT_STACK };
            let font_size = if is_cjk { LYRICS_FONT_SIZE_CJK } else { LYRICS_FONT_SIZE };

            // Center the syllable's core characters under its note while hanging trailing
            // punctuation (especially full-width CJK `，`, `。`, etc.) to the right so
            // characters like `静，` stay visually centered directly under the numeral/notehead.
            let is_trailing_punct = |c: char| {
                matches!(
                    c,
                    '，' | '。' | '、' | '；' | '：' | '！' | '？' | '”' | '’' | '》' | '」'
                        | ',' | '.' | ';' | ':' | '!' | '?' | '"' | '\''
                )
            };
            let core = lyric.text.trim_end_matches(is_trailing_punct);
            let trailing_punct = &lyric.text[core.len()..];
            let punct_shift = if !core.is_empty() && !trailing_punct.is_empty() {
                estimate_text_width(trailing_punct, font_size) * 0.5
            } else {
                0.0
            };

            svg.styled_text(
                center_x + punct_shift, lyric_y,
                &lyric.text,
                font_size,
                "normal",
                LYRICS_COLOR,
                "middle",
                Some(family),
                None,
                Some("middle"),
            );

            // For "begin" / "middle" syllables, place a standalone hyphen centered in the gap
            // between this syllable and the next syllable of the same voice & verse.
            if matches!(lyric.syllabic.as_deref(), Some("begin") | Some("middle")) {
                let my_staff = note.staff.unwrap_or(1);
                let my_voice = note.voice.unwrap_or(1);
                let my_num = lyric.number.max(1);
                let my_half_w = estimate_text_width(&lyric.text, font_size) / 2.0;

                let mut next_edge: Option<f64> = None;
                for j in (i + 1)..measure.notes.len().min(note_positions.len()) {
                    let nn = &measure.notes[j];
                    if nn.staff.unwrap_or(1) != my_staff || nn.voice.unwrap_or(1) != my_voice {
                        continue;
                    }
                    if let Some(nl) = nn.lyrics.iter().find(|l| l.number.max(1) == my_num) {
                        let next_sz = if has_cjk(&nl.text) { LYRICS_FONT_SIZE_CJK } else { LYRICS_FONT_SIZE };
                        let next_half_w = estimate_text_width(&nl.text, next_sz) / 2.0;
                        next_edge = Some(note_positions[j] - next_half_w);
                        break;
                    }
                }
                let left_edge = center_x + my_half_w;
                let right_edge = next_edge.unwrap_or(measure_right_x);
                let hyphen_x = if right_edge > left_edge + 2.0 {
                    (left_edge + right_edge) / 2.0
                } else {
                    left_edge + 3.0
                };
                svg.styled_text(
                    hyphen_x, lyric_y,
                    "-",
                    font_size,
                    "normal",
                    LYRICS_COLOR,
                    "middle",
                    Some(family),
                    None,
                    Some("middle"),
                );
            }
        }
    }
}
