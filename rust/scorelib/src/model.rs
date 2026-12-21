//! Data model for representing a parsed MusicXML score.
//!
//! These structures capture the essential musical information needed
//! for rendering sheet music and audio playback.

use serde::{Deserialize, Serialize};

/// Font/style attributes parsed from a MusicXML `<credit-words>` element.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TextStyle {
    /// Font family (e.g., "Times New Roman", "Arial")
    pub font_family: Option<String>,
    /// Font size in points (e.g., 22.0)
    pub font_size: Option<f64>,
    /// Font weight (e.g., "bold", "normal")
    pub font_weight: Option<String>,
    /// Font style (e.g., "italic", "normal")
    pub font_style: Option<String>,
}

/// A complete musical score parsed from MusicXML.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Score {
    /// Title of the piece
    pub title: Option<String>,
    /// Style for the title text (from `<credit-words>` attributes)
    pub title_style: Option<TextStyle>,
    /// Subtitle
    pub subtitle: Option<String>,
    /// Style for the subtitle text
    pub subtitle_style: Option<TextStyle>,
    /// Composer name
    pub composer: Option<String>,
    /// Style for the composer text
    pub composer_style: Option<TextStyle>,
    /// Arranger name
    pub arranger: Option<String>,
    /// MusicXML version (e.g., "3.1", "4.0")
    pub version: Option<String>,
    /// Software that created the file
    pub software: Option<String>,
    /// Page layout defaults
    pub defaults: Option<Defaults>,
    /// Musical parts (instruments)
    pub parts: Vec<Part>,
    /// Total semitones this score has been transposed by via `transpose_score`.
    /// Runtime-only (not serialized). Jianpu rendering uses it to decide whether
    /// the `1 = X` key label is shown: it is omitted once the score is transposed.
    #[serde(skip)]
    pub transposed_by: i32,
}

/// Page layout and font defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Defaults {
    /// Scaling: millimeters per tenths
    pub millimeters: Option<f64>,
    pub tenths: Option<f64>,
    /// Page dimensions in tenths
    pub page_height: Option<f64>,
    pub page_width: Option<f64>,
    /// Page margins in tenths
    pub left_margin: Option<f64>,
    pub right_margin: Option<f64>,
    pub top_margin: Option<f64>,
    pub bottom_margin: Option<f64>,
    /// Global default font for `<words>` direction elements (`<word-font>`).
    pub word_font: Option<TextStyle>,
    /// Global default font for `<lyric>` elements (`<lyric-font>`).
    pub lyric_font: Option<TextStyle>,
}

/// A musical part (one instrument or voice).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    /// Part identifier (e.g., "P1")
    pub id: String,
    /// Part name from `<part-name>` (e.g., "Classical Guitar")
    pub name: String,
    /// Abbreviated name from `<part-abbreviation>` (e.g., "Guit.")
    pub abbreviation: Option<String>,
    /// Instrument name from `<score-instrument><instrument-name>` (e.g., "Piano")
    pub instrument_name: Option<String>,
    /// MIDI program number
    pub midi_program: Option<i32>,
    /// MIDI channel
    pub midi_channel: Option<i32>,
    /// Ordered list of measures
    pub measures: Vec<Measure>,
}

/// A single measure (bar) of music.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measure {
    /// Measure number
    pub number: i32,
    /// Whether this is an implicit measure (e.g., pickup/anacrusis)
    pub implicit: bool,
    /// Width in tenths (for layout)
    pub width: Option<f64>,
    /// Attributes (key, time, clef) — only present when they change
    pub attributes: Option<Attributes>,
    /// Notes and rests in this measure
    pub notes: Vec<Note>,
    /// Chord symbols
    pub harmonies: Vec<Harmony>,
    /// Barlines (repeat signs, double bars, etc.)
    pub barlines: Vec<Barline>,
    /// Direction elements (tempo, dynamics, text expressions)
    pub directions: Vec<Direction>,
    /// Whether this measure starts a new system (line break)
    pub new_system: bool,
    /// Whether this measure starts a new page
    pub new_page: bool,
}

/// Musical attributes that may change at the start of a measure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attributes {
    /// Divisions per quarter note (determines duration resolution)
    pub divisions: Option<i32>,
    /// Key signature
    pub key: Option<Key>,
    /// Time signature
    pub time: Option<TimeSignature>,
    /// Clef(s) — one per staff.  For single-staff parts this holds one
    /// element; for grand-staff (piano) parts it holds two or more,
    /// each tagged with a staff `number`.
    pub clefs: Vec<Clef>,
    /// Transposition
    pub transpose: Option<Transpose>,
    /// Number of staves in this part (e.g. 2 for piano grand staff)
    pub staves: Option<i32>,
}

/// Key signature.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Key {
    /// Number of sharps (positive) or flats (negative)
    pub fifths: i32,
    /// Mode (e.g., "major", "minor")
    pub mode: Option<String>,
}

/// Time signature.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeSignature {
    /// Numerator (e.g., 3 in 3/4)
    pub beats: i32,
    /// Denominator (e.g., 4 in 3/4)
    pub beat_type: i32,
}

/// Clef definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Clef {
    /// Specific part number this clef belongs to (1-based; defaults to 1)
    pub number: i32,
    /// Clef sign: "G" (treble), "F" (bass), "C" (alto/tenor)
    pub sign: String,
    /// Staff line the clef sits on
    pub line: i32,
    /// Octave transposition (e.g., -1 for guitar's octave-lower treble clef)
    pub octave_change: Option<i32>,
}

/// Transposition information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transpose {
    pub diatonic: i32,
    pub chromatic: i32,
    pub octave_change: Option<i32>,
}

/// Time-modification (e.g. triplet: actual_notes=3, normal_notes=2).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeModification {
    /// Number of notes in the group (e.g. 3 for triplet)
    pub actual_notes: i32,
    /// Number of normal notes this group occupies (e.g. 2 for triplet)
    pub normal_notes: i32,
}

/// A single note or rest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    /// Pitch (None if this is a rest)
    pub pitch: Option<Pitch>,
    /// Duration in divisions
    pub duration: i32,
    /// Voice number (for multi-voice writing)
    pub voice: Option<i32>,
    /// Note type: "whole", "half", "quarter", "eighth", "16th", "32nd"
    pub note_type: Option<String>,
    /// Stem direction: "up" or "down"
    pub stem: Option<String>,
    /// Beam information
    pub beams: Vec<Beam>,
    /// Whether this is a rest
    pub rest: bool,
    /// Whether this rest fills the entire measure (MusicXML: `<rest measure="yes"/>`)
    pub measure_rest: bool,
    /// Whether this note is part of a chord with the previous note
    pub chord: bool,
    /// Whether the note has a dot
    pub dot: bool,
    /// Accidental: "sharp", "flat", "natural", "double-sharp", "flat-flat"
    pub accidental: Option<String>,
    /// Whether this note starts a tie (held into the next note)
    pub tie_start: bool,
    /// Whether this note stops a tie (continuation from a previous note)
    pub tie_stop: bool,
    /// Time-modification (e.g. triplet: 3 notes in the space of 2)
    pub time_modification: Option<TimeModification>,
    /// Whether this note starts a tuplet bracket (notations/tuplet type="start")
    pub tuplet_start: bool,
    /// Whether this note ends a tuplet bracket (notations/tuplet type="stop")
    pub tuplet_stop: bool,
    /// Specific part number (1-based; for multi-staff parts like piano)
    pub staff: Option<i32>,
    /// Default X position in tenths (for layout)
    pub default_x: Option<f64>,
    /// Default Y position in tenths (for layout)
    pub default_y: Option<f64>,
    /// Lyrics attached to this note
    pub lyrics: Vec<Lyric>,
    /// Whether this is a grace note
    pub grace: bool,
    /// Whether this grace note has a slash (acciaccatura vs appoggiatura)
    pub grace_slash: bool,
    /// Slur events on this note (start/stop)
    pub slurs: Vec<SlurEvent>,
    /// Onset of this note within its measure, in divisions, taken from the MusicXML time
    /// cursor (which `<backup>` and `<forward>` move). Chord notes share their principal note's
    /// onset. `None` for notes built outside the parser; timing then falls back to a per-voice clock.
    #[serde(default)]
    pub onset: Option<i32>,
}

/// A slur start or stop event on a note.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlurEvent {
    /// "start" or "stop"
    pub slur_type: String,
    /// Slur ID for matching pairs (1, 2, 3…)
    pub number: i32,
    /// Placement hint from MusicXML: "above" or "below"
    pub placement: Option<String>,
}

/// A lyric syllable attached to a note.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lyric {
    /// Lyric line number (e.g. 1 for verse 1, 2 for verse 2)
    pub number: i32,
    /// The text of this syllable
    pub text: String,
    /// Syllabic type: "single", "begin", "middle", "end"
    pub syllabic: Option<String>,
    /// Font family from `<text font-family="…">`, overrides the global lyric-font default.
    pub font_family: Option<String>,
}

/// Pitch of a note.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pitch {
    /// Note name: A, B, C, D, E, F, G
    pub step: String,
    /// Octave number (middle C = C4)
    pub octave: i32,
    /// Chromatic alteration: -1.0 = flat, 1.0 = sharp, 0.0 = natural
    pub alter: Option<f64>,
}

/// Beam grouping information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Beam {
    /// Beam level (1 = eighth-note beam, 2 = sixteenth-note beam, etc.)
    pub number: i32,
    /// Beam type: "begin", "continue", "end"
    pub beam_type: String,
}

/// A chord symbol (harmony).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Harmony {
    /// Root note
    pub root: HarmonyRoot,
    /// Chord quality: "major", "minor", "dominant", "diminished", etc.
    pub kind: String,
    /// Bass note (for slash chords)
    pub bass: Option<HarmonyRoot>,
    /// Beat offset within the measure, in divisions (quarter-note subdivisions).
    /// Derived from the position of the `<harmony>` element relative to notes
    /// in the MusicXML document order.  0 = start of measure.
    #[serde(default)]
    pub offset_divisions: i32,
}

/// Root or bass note of a harmony.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HarmonyRoot {
    /// Note name: A–G
    pub step: String,
    /// Alteration: -1 = flat, 1 = sharp
    pub alter: Option<f64>,
}

/// A barline (may include repeat signs).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Barline {
    /// Location: "left", "right", "middle"
    pub location: String,
    /// Visual style: "regular", "light-light", "light-heavy", "heavy-light", etc.
    pub bar_style: Option<String>,
    /// Repeat sign
    pub repeat: Option<Repeat>,
    /// Volta bracket (1st/2nd ending)
    pub ending: Option<Ending>,
}

/// A repeat sign on a barline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repeat {
    /// "forward" or "backward"
    pub direction: String,
    /// Number of times the section should be played in total (from the `times`
    /// attribute on a backward repeat).  `None` means "not specified" (default 2).
    pub times: Option<i32>,
}

/// A volta bracket (1st/2nd ending).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ending {
    /// Ending number(s), e.g., "1", "2", "1, 2"
    pub number: String,
    /// "start", "stop", or "discontinue"
    pub ending_type: String,
    /// Display text
    pub text: Option<String>,
}

/// A direction element (tempo, dynamics, text expressions, etc.).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Direction {
    /// Placement: "above" or "below" the staff
    pub placement: Option<String>,
    /// Tempo from <sound tempo="..."> (in BPM)
    pub sound_tempo: Option<f64>,
    /// Metronome marking from <direction-type>/<metronome>
    pub metronome: Option<MetronomeMark>,
    /// Text words from <direction-type>/<words> (e.g., "Allegro", "rit.")
    pub words: Option<String>,
    /// Whether this direction contains a segno sign
    pub segno: bool,
    /// Whether this direction contains a coda sign
    pub coda: bool,
    /// Rehearsal mark text (e.g. "A", "B", "C")
    pub rehearsal: Option<String>,
    /// Navigation jump from <sound>: "dacapo", "dalsegno", "fine", "tocoda"
    pub sound_dacapo: bool,
    pub sound_dalsegno: bool,
    pub sound_fine: bool,
    pub sound_tocoda: bool,
    /// Font style for <words>: "italic", "bold", "bold italic"
    pub words_font_style: Option<String>,
    /// Octave-shift type: "down" (8va — display lower), "up" (8vb — display higher), "stop"
    #[serde(default)]
    pub octave_shift_type: Option<String>,
    /// Octave-shift size: 8 (1 octave), 15 (2 octaves), 22 (3 octaves)
    #[serde(default)]
    pub octave_shift_size: i32,
    /// Dynamic marking from <direction-type>/<dynamics> (e.g., "mf", "mp", "f", "p")
    #[serde(default)]
    pub dynamics: Option<String>,
}

/// A metronome marking (e.g., quarter = 120).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetronomeMark {
    /// Beat unit: "whole", "half", "quarter", "eighth", etc.
    pub beat_unit: String,
    /// Beats per minute
    pub per_minute: i32,
    /// Whether the beat unit is dotted
    pub dotted: bool,
}

impl Score {
    /// Create a new empty score.
    pub fn new() -> Self {
        Self {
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
            parts: Vec::new(),
            transposed_by: 0,
        }
    }

    /// Get the total number of measures across all parts.
    pub fn measure_count(&self) -> usize {
        self.parts.first().map_or(0, |p| p.measures.len())
    }

    /// Get all unique time signatures used in the score.
    pub fn time_signatures(&self) -> Vec<&TimeSignature> {
        let mut sigs = Vec::new();
        for part in &self.parts {
            for measure in &part.measures {
                if let Some(ref attrs) = measure.attributes {
                    if let Some(ref ts) = attrs.time {
                        if !sigs.iter().any(|s: &&TimeSignature| {
                            s.beats == ts.beats && s.beat_type == ts.beat_type
                        }) {
                            sigs.push(ts);
                        }
                    }
                }
            }
        }
        sigs
    }
}

impl Default for Score {
    fn default() -> Self {
        Self::new()
    }
}

impl Pitch {
    /// Convert pitch to MIDI note number.
    /// Middle C (C4) = 60.
    /// Result is clamped to 0..=127 for valid MIDI note range (avoids overflow for extreme octaves).
    pub fn to_midi(&self) -> i32 {
        let step_semitone = match self.step.as_str() {
            "C" => 0,
            "D" => 2,
            "E" => 4,
            "F" => 5,
            "G" => 7,
            "A" => 9,
            "B" => 11,
            _ => 0,
        };
        let alter = self.alter.unwrap_or(0.0) as i32;
        let midi = (self.octave + 1) * 12 + step_semitone + alter;
        midi.clamp(0, 127)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_new_and_measure_count() {
        let score = Score::new();
        assert!(score.title.is_none());
        assert!(score.parts.is_empty());
        assert_eq!(score.measure_count(), 0);
    }

    #[test]
    fn score_measure_count_one_part() {
        let mut score = Score::new();
        score.parts.push(Part {
            id: "P1".to_string(),
            name: "Part".to_string(),
            abbreviation: None,
            instrument_name: None,
            midi_program: None,
            midi_channel: None,
            measures: vec![
                Measure {
                    number: 1,
                    implicit: false,
                    width: None,
                    attributes: None,
                    notes: vec![],
                    harmonies: vec![],
                    barlines: vec![],
                    directions: vec![],
                    new_system: false,
                    new_page: false,
                },
                Measure {
                    number: 2,
                    implicit: false,
                    width: None,
                    attributes: None,
                    notes: vec![],
                    harmonies: vec![],
                    barlines: vec![],
                    directions: vec![],
                    new_system: false,
                    new_page: false,
                },
            ],
        });
        assert_eq!(score.measure_count(), 2);
    }

    #[test]
    fn score_time_signatures() {
        let mut score = Score::new();
        let ts = TimeSignature { beats: 3, beat_type: 4 };
        score.parts.push(Part {
            id: "P1".to_string(),
            name: "P".to_string(),
            abbreviation: None,
            instrument_name: None,
            midi_program: None,
            midi_channel: None,
            measures: vec![Measure {
                number: 1,
                implicit: false,
                width: None,
                attributes: Some(Attributes {
                    divisions: Some(4),
                    key: None,
                    time: Some(ts.clone()),
                    clefs: vec![],
                    transpose: None,
                    staves: None,
                }),
                notes: vec![],
                harmonies: vec![],
                barlines: vec![],
                directions: vec![],
                new_system: false,
                new_page: false,
            }],
        });
        let sigs = score.time_signatures();
        assert_eq!(sigs.len(), 1);
        assert_eq!(sigs[0].beats, 3);
        assert_eq!(sigs[0].beat_type, 4);
    }

    #[test]
    fn pitch_to_midi_c4() {
        let p = Pitch { step: "C".to_string(), octave: 4, alter: None };
        assert_eq!(p.to_midi(), 60);
    }

    #[test]
    fn pitch_to_midi_with_alter() {
        let p = Pitch { step: "F".to_string(), octave: 3, alter: Some(1.0) };
        assert_eq!(p.to_midi(), 54); // F#3
        let p = Pitch { step: "B".to_string(), octave: 4, alter: Some(-1.0) };
        assert_eq!(p.to_midi(), 70); // Bb4
    }

    #[test]
    fn pitch_to_midi_extreme_octaves_clamped() {
        let p = Pitch { step: "C".to_string(), octave: -2, alter: None };
        assert_eq!(p.to_midi(), 0);
        let p = Pitch { step: "G".to_string(), octave: 9, alter: None };
        assert_eq!(p.to_midi(), 127);
    }
}
