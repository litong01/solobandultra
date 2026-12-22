//! Home-staff assignment for staff selection.
//!
//! Selection works per part (instrument). A voice belongs to the staff where it starts: its
//! "home staff". Some MusicXML writes a voice that crosses between staves (for example the left
//! hand of a piano part playing a phrase on the upper staff). Those notes must not be lost when
//! the user picks only one of the part's staves:
//!
//! - When every staff of the part is selected, the score is drawn exactly as written.
//! - When only some staves are selected, a cross-staff voice is drawn on its home staff if that
//!   staff is selected, and is left out if its home staff is not selected.
//!
//! A voice whose notes sound at the same time on two different staves is not one cross-staff
//! line. It is independent voices that share a voice number, so it keeps its written staff.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use super::layout::detect_staves;
use crate::model::{Note, Part, Score};

/// Home staff (local 1-based) for every voice of `part` that crosses between staves.
fn cross_staff_home_staves(part: &Part) -> HashMap<i32, i32> {
    let mut staves_by_voice: HashMap<i32, HashSet<i32>> = HashMap::new();
    for measure in &part.measures {
        for note in &measure.notes {
            if let (Some(voice), Some(staff)) = (note.voice, note.staff) {
                staves_by_voice.entry(voice).or_default().insert(staff);
            }
        }
    }

    let mut homes = HashMap::new();
    for (&voice, staves) in &staves_by_voice {
        if staves.len() < 2 {
            continue;
        }
        if let Some(home) = home_staff_for_voice(part, voice) {
            homes.insert(voice, home);
        }
    }
    homes
}

/// Home staff of one voice, or `None` when the voice is independent across staves or its timing
/// is unknown (in which case its notes keep their written staff).
fn home_staff_for_voice(part: &Part, voice: i32) -> Option<i32> {
    let mut home: Option<i32> = None;

    for measure in &part.measures {
        let mut sounding: Vec<&Note> = Vec::new();
        let mut first_in_measure: Option<&Note> = None;

        for note in measure.notes.iter().filter(|n| n.voice == Some(voice)) {
            // Timing is required to tell a cross-staff voice from independent voices.
            note.onset?;
            if note.chord || note.grace || note.measure_rest {
                continue;
            }
            if note.staff.is_none() {
                continue;
            }
            if first_in_measure.map_or(true, |f| note.onset < f.onset) {
                first_in_measure = Some(note);
            }
            if !note.rest {
                sounding.push(note);
            }
        }

        // Two sounding notes of this voice on different staves at the same time mean the voice
        // is really two independent voices.
        for (i, a) in sounding.iter().enumerate() {
            for b in &sounding[i + 1..] {
                if a.staff == b.staff {
                    continue;
                }
                let (a_on, b_on) = (a.onset?, b.onset?);
                let overlaps = a_on < b_on + b.duration && b_on < a_on + a.duration;
                if overlaps {
                    return None;
                }
            }
        }

        if home.is_none() {
            if let Some(first) = first_in_measure {
                home = first.staff;
            }
        }
    }

    home
}

/// Rebuild one part for a partial staff selection: cross-staff voices move onto their home
/// staff, or are removed when their home staff is not selected.
fn reassign_part(part: &Part, selected_staves: &[usize], homes: &HashMap<i32, i32>) -> Part {
    let mut out = part.clone();
    for measure in &mut out.measures {
        measure.notes.retain_mut(|note| {
            let Some(voice) = note.voice else { return true };
            let Some(&home) = homes.get(&voice) else { return true };
            if home > 0 && selected_staves.contains(&(home as usize)) {
                note.staff = Some(home);
                true
            } else {
                false
            }
        });
    }
    out
}

/// Apply staff selection to `score` so that cross-staff voices follow their home staff.
///
/// `parts_with_staves` is the resolved selection `(part_index, selected local staves)`, as built
/// by the renderer. Returns the original score (borrowed) when nothing needs to change.
pub(super) fn apply_staff_selection<'a>(
    score: &'a Score,
    parts_with_staves: &[(usize, Vec<usize>)],
) -> Cow<'a, Score> {
    let mut changed: Option<Score> = None;

    for (pidx, selected) in parts_with_staves {
        let Some(part) = score.parts.get(*pidx) else { continue };
        let total = detect_staves(part);
        if (1..=total).all(|s| selected.contains(&s)) {
            // Whole part shown: draw every voice where MusicXML writes it.
            continue;
        }
        let homes = cross_staff_home_staves(part);
        if homes.is_empty() {
            continue;
        }
        let out = changed.get_or_insert_with(|| score.clone());
        out.parts[*pidx] = reassign_part(part, selected, &homes);
    }

    match changed {
        Some(score) => Cow::Owned(score),
        None => Cow::Borrowed(score),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_musicxml;

    /// One piano part, two staves, one measure of 4 quarter-note beats.
    /// Voice 2 starts on staff 2 and alternates to staff 1 (a cross-staff voice).
    /// Voice 1 stays on staff 1.
    const CROSS_STAFF_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
  <part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes>
        <divisions>1</divisions>
        <time><beats>4</beats><beat-type>4</beat-type></time>
        <staves>2</staves>
        <clef number="1"><sign>G</sign><line>2</line></clef>
        <clef number="2"><sign>F</sign><line>4</line></clef>
      </attributes>
      <note><pitch><step>C</step><octave>3</octave></pitch><duration>1</duration><voice>2</voice><type>quarter</type><staff>2</staff></note>
      <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice><type>quarter</type><staff>1</staff></note>
      <note><pitch><step>G</step><octave>3</octave></pitch><duration>1</duration><voice>2</voice><type>quarter</type><staff>2</staff></note>
      <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>2</voice><type>quarter</type><staff>1</staff></note>
      <backup><duration>4</duration></backup>
      <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type><staff>1</staff></note>
    </measure>
  </part>
</score-partwise>"#;

    /// Two voices numbered 1 on two staves that sound at the same time: independent voices.
    const INDEPENDENT_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
  <part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes>
        <divisions>1</divisions>
        <time><beats>4</beats><beat-type>4</beat-type></time>
        <staves>2</staves>
        <clef number="1"><sign>G</sign><line>2</line></clef>
        <clef number="2"><sign>F</sign><line>4</line></clef>
      </attributes>
      <note><pitch><step>C</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>half</type><staff>1</staff></note>
      <backup><duration>2</duration></backup>
      <note><pitch><step>C</step><octave>3</octave></pitch><duration>2</duration><voice>1</voice><type>half</type><staff>2</staff></note>
      <note><pitch><step>E</step><octave>5</octave></pitch><duration>2</duration><voice>1</voice><type>half</type><staff>1</staff></note>
    </measure>
  </part>
</score-partwise>"#;

    fn voice_notes(score: &Score, voice: i32) -> Vec<(Option<i32>, bool)> {
        score.parts[0].measures[0]
            .notes
            .iter()
            .filter(|n| n.voice == Some(voice))
            .map(|n| (n.staff, n.rest))
            .collect()
    }

    #[test]
    fn cross_staff_voice_follows_home_staff_when_only_home_is_selected() {
        let score = parse_musicxml(CROSS_STAFF_XML).unwrap();
        let out = apply_staff_selection(&score, &[(0, vec![2])]);
        let notes = voice_notes(&out, 2);
        assert_eq!(notes.len(), 4, "no cross-staff note may be dropped");
        assert!(notes.iter().all(|(staff, _)| *staff == Some(2)), "drawn on home staff 2");
    }

    #[test]
    fn cross_staff_voice_is_left_out_when_home_is_not_selected() {
        let score = parse_musicxml(CROSS_STAFF_XML).unwrap();
        let out = apply_staff_selection(&score, &[(0, vec![1])]);
        assert!(voice_notes(&out, 2).is_empty(), "voice 2 belongs to staff 2");
        assert_eq!(voice_notes(&out, 1).len(), 1, "staff-1 voice stays");
    }

    #[test]
    fn full_selection_keeps_score_as_written() {
        let score = parse_musicxml(CROSS_STAFF_XML).unwrap();
        let out = apply_staff_selection(&score, &[(0, vec![1, 2])]);
        assert!(matches!(out, Cow::Borrowed(_)));
    }

    #[test]
    fn overlapping_voice_numbers_across_staves_are_independent() {
        let score = parse_musicxml(INDEPENDENT_XML).unwrap();
        let out = apply_staff_selection(&score, &[(0, vec![2])]);
        assert!(matches!(out, Cow::Borrowed(_)), "independent voices keep written staves");
        let staves: Vec<Option<i32>> = voice_notes(&out, 1).iter().map(|(s, _)| *s).collect();
        assert_eq!(staves, vec![Some(1), Some(2), Some(1)]);
    }

    #[test]
    fn chopin_cross_staff_voice_is_not_lost_on_either_staff() {
        let score = crate::parse_file("../../sheetmusic/chopin-trois-valses.mxl").unwrap();
        let total = |s: &Score| -> usize {
            s.parts[0].measures.iter().map(|m| m.notes.iter().filter(|n| n.voice == Some(5)).count()).sum()
        };
        let before = total(&score);
        let staff2 = apply_staff_selection(&score, &[(0, vec![2])]);
        assert_eq!(total(&staff2), before, "voice 5 notes all kept when staff 2 is selected");
        assert!(
            staff2.parts[0].measures.iter().flat_map(|m| m.notes.iter()).filter(|n| n.voice == Some(5))
                .all(|n| n.staff == Some(2)),
            "voice 5 drawn on its home staff 2"
        );
    }
}
