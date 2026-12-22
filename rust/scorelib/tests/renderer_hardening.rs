//! Renderer hardening & stress tests: malformed MusicXML inputs, extreme dimensions,
//! XML-special characters, degenerate tuplets, out-of-range key/staff indices, and
//! NaN/Infinity guards across both staff and jianpu rendering modes.

use scorelib::{
    model::*,
    parse_musicxml,
    renderer::{compute_measure_positions, render_score_to_svg},
};

const BASE_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<work><work-title>Hardening Test</work-title></work>
<part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>1</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>4</beats><beat-type>4</beat-type></time>
      <clef><sign>G</sign><line>2</line></clef>
    </attributes>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>
    <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>
    <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>
    <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>
  </measure>
</part>
</score-partwise>"#;

fn assert_clean_svg(svg: &str, context: &str) {
    assert!(svg.starts_with("<svg"), "{context}: must start with <svg");
    assert!(svg.trim_end().ends_with("</svg>"), "{context}: must end with </svg>");
    assert!(!svg.contains("NaN"), "{context}: SVG must not contain NaN");
    assert!(!svg.contains("inf\""), "{context}: SVG must not contain inf attribute");
    assert!(!svg.contains("-inf"), "{context}: SVG must not contain -inf");
}

#[test]
fn empty_and_zero_measure_scores_do_not_panic() {
    let mut empty = parse_musicxml(BASE_XML).expect("parse base");
    empty.parts.clear();
    for use_jianpu in [false, true] {
        let svg = render_score_to_svg(&empty, None, None, use_jianpu, 0);
        assert_clean_svg(&svg, "empty score");
        let (mp, sp) = compute_measure_positions(&empty, None, None, use_jianpu);
        assert!(mp.is_empty() && sp.is_empty());
    }

    let mut zero_measures = parse_musicxml(BASE_XML).expect("parse base");
    zero_measures.parts[0].measures.clear();
    for use_jianpu in [false, true] {
        let svg = render_score_to_svg(&zero_measures, None, None, use_jianpu, 0);
        assert_clean_svg(&svg, "zero measures");
        let (mp, sp) = compute_measure_positions(&zero_measures, None, None, use_jianpu);
        assert!(mp.is_empty() && sp.is_empty());
    }
}

#[test]
fn extreme_and_invalid_page_widths_produce_valid_svg() {
    let score = parse_musicxml(BASE_XML).expect("parse base");

    let widths = [
        None,
        Some(0.0),
        Some(-500.0),
        Some(f64::NAN),
        Some(f64::INFINITY),
        Some(f64::NEG_INFINITY),
        Some(1.0),
        Some(50.0),
        Some(200.0),
        Some(50_000.0),
    ];
    for w in widths {
        for use_jianpu in [false, true] {
            let label = format!("page_width={w:?}, jianpu={use_jianpu}");
            let svg = render_score_to_svg(&score, w, None, use_jianpu, 0);
            assert_clean_svg(&svg, &label);
            let (mp, sp) = compute_measure_positions(&score, w, None, use_jianpu);
            assert_eq!(mp.len(), 1, "{label}");
            assert_eq!(sp.len(), 1, "{label}");
            assert!(sp[0].0.is_finite() && sp[0].1.is_finite() && sp[0].2.is_finite());
        }
    }
}

#[test]
fn degenerate_tuplet_actual_notes_zero_or_negative_does_not_hang() {
    let mut score = parse_musicxml(BASE_XML).expect("parse base");
    let notes = &mut score.parts[0].measures[0].notes;
    notes[0].time_modification = Some(TimeModification { actual_notes: 0, normal_notes: 2 });
    notes[1].time_modification = Some(TimeModification { actual_notes: -3, normal_notes: 2 });
    notes[2].tuplet_start = true;
    notes[2].time_modification = Some(TimeModification { actual_notes: 0, normal_notes: 0 });
    notes[3].time_modification = Some(TimeModification { actual_notes: 1, normal_notes: 1 });

    for use_jianpu in [false, true] {
        let svg = render_score_to_svg(&score, Some(700.0), None, use_jianpu, 0);
        assert_clean_svg(&svg, "degenerate tuplets");
    }
}

#[test]
fn malformed_attributes_zero_divisions_zero_time_out_of_range_fifths_and_staves() {
    let mut score = parse_musicxml(BASE_XML).expect("parse base");
    let m1 = &mut score.parts[0].measures[0];
    m1.implicit = true;
    m1.notes[0].duration = 0;
    m1.notes[0].staff = Some(-1);
    m1.notes[1].duration = -5;
    m1.notes[1].staff = Some(99);
    m1.notes[2].duration = i32::MAX / 2;
    m1.notes[3].duration = i32::MAX / 2;
    if let Some(ref mut attrs) = m1.attributes {
        attrs.divisions = Some(0);
        attrs.key = Some(Key { fifths: 12, mode: None });
        attrs.time = Some(TimeSignature { beats: 0, beat_type: 0 });
        attrs.staves = Some(0);
        attrs.clefs = vec![
            Clef { sign: "G".to_string(), line: 2, number: -1, octave_change: None },
            Clef { sign: "F".to_string(), line: 4, number: 99, octave_change: None },
        ];
    }

    let mut m2 = score.parts[0].measures[0].clone();
    m2.number = 2;
    m2.implicit = false;
    m2.notes.truncate(1);
    m2.notes[0].duration = 1;
    m2.notes[0].staff = Some(1);
    if let Some(ref mut attrs) = m2.attributes {
        attrs.divisions = Some(-4);
        attrs.key = Some(Key { fifths: -12, mode: Some("minor".to_string()) });
        attrs.time = Some(TimeSignature { beats: -3, beat_type: -4 });
        attrs.staves = None;
        attrs.clefs.clear();
    }
    score.parts[0].measures.push(m2);

    for use_jianpu in [false, true] {
        let svg = render_score_to_svg(&score, Some(700.0), None, use_jianpu, 0);
        assert_clean_svg(&svg, "malformed attributes");
    }
}

#[test]
fn xml_special_characters_are_escaped_across_all_text_fields() {
    let payload = r#"A & B <script>alert("x")</script>"#;
    let mut score = parse_musicxml(BASE_XML).expect("parse base");
    score.title = Some(payload.to_string());
    score.composer = Some(payload.to_string());
    score.parts[0].name = payload.to_string();
    score.parts[0].measures[0].notes[0].lyrics.push(Lyric {
        number: 1,
        text: payload.to_string(),
        syllabic: Some("single".to_string()),
        font_family: None,
    });

    for use_jianpu in [false, true] {
        let svg = render_score_to_svg(&score, Some(700.0), None, use_jianpu, 0);
        assert_clean_svg(&svg, "xml escaping");
        assert!(
            !svg.contains("<script>"),
            "raw <script> must never appear unescaped in SVG (jianpu={use_jianpu})"
        );
        assert!(
            svg.contains("&lt;script&gt;") && svg.contains("&amp;"),
            "XML entities must be escaped in SVG (jianpu={use_jianpu})"
        );
    }
}

#[test]
fn uneven_part_measure_counts_and_out_of_range_staff_selection_do_not_panic() {
    let mut score = parse_musicxml(BASE_XML).expect("parse base");
    let m1 = score.parts[0].measures[0].clone();
    let mut part2 = score.parts[0].clone();
    part2.id = "P2".to_string();
    part2.name = "Part 2".to_string();
    score.parts[0].measures.push(m1.clone());
    score.parts[0].measures.push(m1);
    score.parts.push(part2);

    for staff_sel in [None, Some(&[1][..]), Some(&[2][..]), Some(&[0, 99][..])] {
        for use_jianpu in [false, true] {
            let svg = render_score_to_svg(&score, Some(700.0), staff_sel, use_jianpu, 0);
            assert_clean_svg(&svg, "uneven parts");
        }
    }
}
