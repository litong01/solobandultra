//! Rendering tests — parse sample files and render to SVG.

use scorelib::{parse_file, render_score_to_svg, render_file_to_svg};
use std::path::PathBuf;

fn sheetmusic_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sheetmusic")
}

fn output_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("test_output");
    std::fs::create_dir_all(&dir).ok();
    dir
}

#[test]
fn render_auld_lang_syne_svg() {
    let path = sheetmusic_dir().join("auld-lang-syne.musicxml");
    let svg = render_file_to_svg(&path, None, 0, None, false).expect("Failed to render auld-lang-syne");

    assert!(svg.starts_with("<svg"), "Output should be SVG");
    assert!(svg.contains("</svg>"), "SVG should be closed");
    assert!(svg.contains("Auld Lang Syne"), "SVG should contain title");
    assert!(svg.contains("<line"), "SVG should contain lines (staff lines)");
    assert!(svg.contains("<ellipse"), "SVG should contain ellipses (noteheads)");

    let out = output_dir().join("auld-lang-syne.svg");
    std::fs::write(&out, &svg).expect("Failed to write SVG");
}

#[test]
fn render_tongnian_svg() {
    let path = sheetmusic_dir().join("茉莉花.mxl");
    let svg = render_file_to_svg(&path, None, 0, None, false).expect("Failed to render 茉莉花");

    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("茉莉花"), "SVG should contain Chinese title");
    assert!(svg.contains("<ellipse"), "SVG should contain noteheads");

    let out = output_dir().join("tongnian.svg");
    std::fs::write(&out, &svg).expect("Failed to write SVG");
    println!("✓ Rendered 茉莉花.svg ({} bytes)", svg.len());
    println!("  Output: {}", out.display());
}

#[test]
fn render_chopin_trois_valses_svg() {
    let path = sheetmusic_dir().join("chopin-trois-valses.mxl");
    let svg = render_file_to_svg(&path, None, 0, None, false).expect("Failed to render chopin-trois-valses");

    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("</svg>"));
    assert!(svg.contains("<ellipse"), "SVG should contain noteheads");

    let out = output_dir().join("chopin-trois-valses.svg");
    std::fs::write(&out, &svg).expect("Failed to write SVG");
    println!("✓ Rendered chopin-trois-valses.svg ({} bytes)", svg.len());
    println!("  Output: {}", out.display());
}

#[test]
fn render_produces_valid_svg_dimensions() {
    let path = sheetmusic_dir().join("auld-lang-syne.musicxml");
    let score = parse_file(&path).unwrap();
    let svg = render_score_to_svg(&score, None, None, false, 0);

    // Check viewBox is present
    assert!(svg.contains("viewBox="), "SVG should have viewBox");
    assert!(svg.contains("width="), "SVG should have width");
    assert!(svg.contains("height="), "SVG should have height");
}

#[test]
fn render_narrow_phone_width() {
    // Simulate a phone screen (390pt wide)
    let phone_width = Some(390.0);

    let path = sheetmusic_dir().join("auld-lang-syne.musicxml");
    let score = parse_file(&path).unwrap();

    let svg_wide = render_score_to_svg(&score, None, None, false, 0);
    let svg_narrow = render_score_to_svg(&score, phone_width, None, false, 0);

    // Narrow SVG should be taller (more systems) since fewer measures fit per line
    assert!(svg_narrow.contains("viewBox=\"0 0 390"));
    assert!(svg_wide.contains("viewBox=\"0 0 820"));

    // Narrow SVG should have more systems → taller total height
    let height_wide = extract_height(&svg_wide);
    let height_narrow = extract_height(&svg_narrow);
    assert!(
        height_narrow > height_wide,
        "Narrow layout ({}) should be taller than wide layout ({})",
        height_narrow, height_wide
    );

    // Write both for visual comparison
    let out_wide = output_dir().join("asa-branca-wide.svg");
    let out_narrow = output_dir().join("asa-branca-phone.svg");
    std::fs::write(&out_wide, &svg_wide).ok();
    std::fs::write(&out_narrow, &svg_narrow).ok();
    println!("✓ Wide (820): height={}, Narrow (390): height={}", height_wide, height_narrow);
}

#[test]
fn render_greensleeves_svg() {
    let path = sheetmusic_dir().join("greensleeves.musicxml");
    let svg = render_file_to_svg(&path, None, 0, None, false).expect("Failed to render greensleeves");

    assert!(svg.starts_with("<svg"), "Output should be SVG");
    assert!(svg.contains("</svg>"), "SVG should be closed");
    assert!(svg.contains("Greensleeves"), "SVG should contain title");
    assert!(svg.contains("<line"), "SVG should contain lines (staff lines)");
    assert!(svg.contains("<ellipse"), "SVG should contain ellipses (noteheads)");

    let out = output_dir().join("greensleeves.svg");
    std::fs::write(&out, &svg).expect("Failed to write SVG");
}

#[test]
fn render_amazing_grace_english_lyrics_staff_and_jianpu() {
    let path = sheetmusic_dir().join("amazing-grace.mxl");
    let svg_staff = render_file_to_svg(&path, None, 0, None, false).expect("Failed to render amazing-grace staff");
    let svg_jianpu = render_file_to_svg(&path, None, 0, None, true).expect("Failed to render amazing-grace jianpu");

    for svg in [&svg_staff, &svg_jianpu] {
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("Amazing Grace"));
        assert!(svg.contains("grace,"));
        assert!(svg.contains("wretch"));
        assert!(svg.contains("see."));
    }
}

// ═══════════════════════════════════════════════════════════════════════
// Jianpu (numbered notation) rendering
// ═══════════════════════════════════════════════════════════════════════

#[test]
fn render_jianpu_auld_lang_syne() {
    let path = sheetmusic_dir().join("auld-lang-syne.musicxml");
    let svg = render_file_to_svg(&path, None, 0, None, true).expect("Failed to render auld-lang-syne in jianpu");

    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("</svg>"));
    assert!(svg.contains("Auld Lang Syne"));
    assert!(svg.contains("1 = "), "Jianpu key label should appear");
    // Jianpu uses text for digits rather than staff noteheads (allow at most a metronome mark ellipse)
    assert!(svg.matches("<ellipse").count() <= 2, "Jianpu should not draw staff noteheads");

    let out = output_dir().join("auld-lang-syne-jianpu.svg");
    std::fs::write(&out, &svg).ok();
}

#[test]
fn render_jianpu_with_transpose() {
    // Transpose +2 semitones; jianpu scale degrees should reflect concert key so displayed digit matches what you play
    let path = sheetmusic_dir().join("auld-lang-syne.musicxml");
    let svg = render_file_to_svg(&path, None, 2, None, true).expect("Failed to render transposed jianpu");

    assert!(svg.starts_with("<svg"));
    // Transposed scores omit the `1 = X` label: digits are relative to the concert key and
    // accidentals/octave dots carry the transposition, so a fixed key label would contradict them.
    assert!(!svg.contains("1 = "), "Key label must be omitted when transposed");
    assert!(svg.matches("<ellipse").count() <= 2, "Jianpu should not draw staff noteheads");

    // Untransposed render of the same piece keeps the label.
    let untransposed = render_file_to_svg(&path, None, 0, None, true).expect("Failed to render jianpu");
    assert!(untransposed.contains("1 = "), "Key label should appear at zero transpose");
}

#[test]
fn render_jianpu_tongnian() {
    let path = sheetmusic_dir().join("茉莉花.mxl");
    let svg = render_file_to_svg(&path, None, 0, None, true).expect("Failed to render 茉莉花 in jianpu");

    assert!(svg.starts_with("<svg"));
    assert!(svg.contains("茉莉花"));
    assert!(svg.contains("1 = "));
    println!("✓ Rendered 茉莉花 in jianpu ({} bytes)", svg.len());
}

// ═══════════════════════════════════════════════════════════════════════
// Edge cases: empty score, parts filter
// ═══════════════════════════════════════════════════════════════════════

#[test]
fn render_empty_score_returns_message_svg() {
    use scorelib::Score;
    let score = Score::new();
    let svg = render_score_to_svg(&score, None, None, false, 0);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("No parts"));
}

#[test]
fn render_with_parts_filter() {
    let path = sheetmusic_dir().join("chopin-trois-valses.mxl");
    let score = parse_file(&path).unwrap();
    // Request only first staff
    let svg = render_score_to_svg(&score, None, Some(&[1]), false, 0);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("viewBox="));
}

/// Smoke-test score contains slurs and ties; rendering should produce path elements for them.
#[test]
fn render_smoke_test_includes_slur_and_tie_paths() {
    let path = sheetmusic_dir().join("smoke-test.musicxml");
    let score = parse_file(&path).unwrap();
    let svg = render_score_to_svg(&score, None, None, false, 0);
    assert!(svg.contains("<svg"));
    assert!(svg.contains("<path"), "Rendered score with slurs/ties should contain path elements");
}

fn extract_height(svg: &str) -> f64 {
    // Extract height from: height="1234"
    svg.split("height=\"")
        .nth(1)
        .and_then(|s| s.split('"').next())
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0)
}

/// Two voices on one staff with different words get separate lyric lines; a syllable both voices
/// sing at the same beat is printed once.
#[test]
fn render_two_voices_lyrics_stack_and_shared_words_print_once() {
    fn note(step: &str, oct: i32, dur: i32, ty: &str, voice: i32, lyrics: &[(i32, &str, &str)]) -> String {
        let mut s = format!(
            "<note><pitch><step>{step}</step><octave>{oct}</octave></pitch><duration>{dur}</duration><type>{ty}</type><voice>{voice}</voice><staff>1</staff>"
        );
        for (num, syl, text) in lyrics {
            s.push_str(&format!("<lyric number=\"{num}\"><syllabic>{syl}</syllabic><text>{text}</text></lyric>"));
        }
        s.push_str("</note>");
        s
    }
    let attrs = "<attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><staves>1</staves><clef><sign>G</sign><line>2</line></clef></attributes>";
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<score-partwise version=\"3.1\">
<part-list><score-part id=\"P1\"><part-name>Choir</part-name></score-part></part-list>
<part id=\"P1\">
<measure number=\"1\">{attrs}
{}{}{}{}
<backup><duration>4</duration></backup>
{}{}{}{}
</measure>
<measure number=\"2\">
{}
<backup><duration>4</duration></backup>
{}
</measure>
</part>
</score-partwise>",
        note("C", 5, 1, "quarter", 1, &[(1, "begin", "Glo"), (2, "begin", "Praise")]),
        note("D", 5, 1, "quarter", 1, &[(1, "end", "ry"), (2, "end", "be")]),
        note("E", 5, 1, "quarter", 1, &[(1, "single", "to"), (2, "single", "to")]),
        note("F", 5, 1, "quarter", 1, &[(1, "single", "God"), (2, "single", "God")]),
        note("C", 4, 1, "quarter", 2, &[(1, "begin", "Glo")]),
        note("D", 4, 1, "quarter", 2, &[(1, "end", "ry")]),
        note("E", 4, 1, "quarter", 2, &[(1, "single", "a-")]),
        note("F", 4, 1, "quarter", 2, &[(1, "single", "bove")]),
        note("C", 5, 4, "whole", 1, &[(1, "single", "Lord")]),
        note("C", 4, 4, "whole", 2, &[(1, "single", "Lord")]),
    );
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");
    let svg = scorelib::render_score_to_svg(&score, Some(700.0), None, false, 0);

    // Shared syllables print once (soprano's copy wins); hyphens render as centered `-` between syllables.
    assert_eq!(svg.matches(">Glo<").count(), 1, "shared 'Glo' should print once");
    assert_eq!(svg.matches(">ry<").count(), 1, "shared 'ry' should print once");
    assert_eq!(svg.matches(">Lord<").count(), 1, "shared 'Lord' should print once");
    // Each voice's own words print once.
    assert_eq!(svg.matches(">Praise<").count(), 1);
    assert_eq!(svg.matches(">-<").count(), 2, "centered hyphens should render for Glo-ry and Praise-be");
    assert_eq!(svg.matches(">a-<").count(), 1);
    assert_eq!(svg.matches(">bove<").count(), 1);

    // The alto's words sit on a line below the soprano's two verse lines.
    let y_of = |needle: &str| -> f64 {
        let start = svg.find(needle).expect("text present");
        let tail = &svg[..start];
        let y_at = tail.rfind(" y=\"").expect("y attr") + 4;
        let rest = &tail[y_at..];
        rest[..rest.find('"').unwrap()].parse().unwrap()
    };
    let praise_y = y_of(">Praise<");
    let alto_y = y_of(">a-<");
    assert!(alto_y > praise_y, "alto line ({alto_y}) should sit below soprano verse 2 ({praise_y})");
}

/// Two-staff SATB score (Soprano+Alto on Staff 1, Tenor+Bass on Staff 2) with both shared and
/// distinct lyrics: verify that neither staff nor jianpu drops any notes or lyrics when rendering
/// All staves, Staff 1 only, or Staff 2 only.
#[test]
fn render_satb_never_drops_notes_or_lyrics_in_staff_or_jianpu() {
    fn note(step: &str, oct: i32, voice: i32, staff: i32, lyrics: &[(i32, &str)]) -> String {
        let mut s = format!(
            "<note><pitch><step>{step}</step><octave>{oct}</octave></pitch><duration>4</duration><type>whole</type><voice>{voice}</voice><staff>{staff}</staff>"
        );
        for (num, text) in lyrics {
            s.push_str(&format!("<lyric number=\"{num}\"><syllabic>single</syllabic><text>{text}</text></lyric>"));
        }
        s.push_str("</note>");
        s
    }
    let attrs = "<attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><staves>2</staves><clef number=\"1\"><sign>G</sign><line>2</line></clef><clef number=\"2\"><sign>F</sign><line>4</line></clef></attributes>";
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<score-partwise version=\"3.1\">
<part-list><score-part id=\"P1\"><part-name>SATB</part-name></score-part></part-list>
<part id=\"P1\">
<measure number=\"1\">{attrs}
{}
<backup><duration>4</duration></backup>
{}
<backup><duration>4</duration></backup>
{}
<backup><duration>4</duration></backup>
{}
</measure>
</part>
</score-partwise>",
        // Staff 1: Soprano (G5 = 5, "Sop") + Alto (E4 = 3, "Alt")
        note("G", 5, 1, 1, &[(1, "Shared"), (2, "Sop")]),
        note("E", 4, 2, 1, &[(1, "Alt")]),
        // Staff 2: Tenor (C4 = 1, "Shared" + "Ten") + Bass (F3 = 4, "Bas")
        note("C", 4, 5, 2, &[(1, "Shared"), (2, "Ten")]),
        note("F", 3, 6, 2, &[(1, "Bas")]),
    );
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");

    for use_jianpu in [false, true] {
        let mode = if use_jianpu { "jianpu" } else { "staff" };

        // All staves: every distinct lyric is present; "Shared" prints once.
        let svg_all = scorelib::render_score_to_svg(&score, Some(700.0), None, use_jianpu, 0);
        assert_eq!(svg_all.matches(">Shared<").count(), 1, "{mode} all: Shared should print once");
        assert_eq!(svg_all.matches(">Sop<").count(), 1, "{mode} all: Sop missing");
        assert_eq!(svg_all.matches(">Alt<").count(), 1, "{mode} all: Alt missing");
        assert_eq!(svg_all.matches(">Ten<").count(), 1, "{mode} all: Ten missing");
        assert_eq!(svg_all.matches(">Bas<").count(), 1, "{mode} all: Bas missing");
        if use_jianpu {
            // All four scale degrees (5, 3, 1, 4) must be rendered.
            for d in ["5", "3", "1", "4"] {
                assert!(svg_all.contains(&format!(">{d}<")), "jianpu all: missing numeral {d}");
            }
        }

        // Staff 1 only: Soprano + Alto notes & lyrics present, Staff 2 excluded.
        let svg_s1 = scorelib::render_score_to_svg(&score, Some(700.0), Some(&[1]), use_jianpu, 0);
        assert_eq!(svg_s1.matches(">Shared<").count(), 1, "{mode} s1: Shared missing");
        assert_eq!(svg_s1.matches(">Sop<").count(), 1, "{mode} s1: Sop missing");
        assert_eq!(svg_s1.matches(">Alt<").count(), 1, "{mode} s1: Alt missing");
        assert_eq!(svg_s1.matches(">Ten<").count(), 0, "{mode} s1: Ten should not appear");
        assert_eq!(svg_s1.matches(">Bas<").count(), 0, "{mode} s1: Bas should not appear");
        if use_jianpu {
            assert!(svg_s1.contains(">5<") && svg_s1.contains(">3<"), "jianpu s1: missing S/A notes");
        }

        // Staff 2 only: Tenor + Bass notes & lyrics present (including "Shared", NOT stolen by Staff 1!).
        let svg_s2 = scorelib::render_score_to_svg(&score, Some(700.0), Some(&[2]), use_jianpu, 0);
        assert_eq!(svg_s2.matches(">Shared<").count(), 1, "{mode} s2: Shared was lost when Staff 1 was unselected!");
        assert_eq!(svg_s2.matches(">Ten<").count(), 1, "{mode} s2: Ten missing");
        assert_eq!(svg_s2.matches(">Bas<").count(), 1, "{mode} s2: Bas missing");
        assert_eq!(svg_s2.matches(">Sop<").count(), 0, "{mode} s2: Sop should not appear");
        assert_eq!(svg_s2.matches(">Alt<").count(), 0, "{mode} s2: Alt should not appear");
        if use_jianpu {
            assert!(svg_s2.contains(">1<") && svg_s2.contains(">4<"), "jianpu s2: missing T/B notes");
        }
    }
}

/// Sparse verse numbers (e.g. only verses 2 and 4 in a system) must not leave blank lines
/// and must render every syllable in both staff and jianpu modes; grace notes at the same beat
/// as a main note must also render without being dropped.
#[test]
fn render_sparse_verses_and_grace_notes_in_staff_and_jianpu() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
  <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>
      <note><grace slash="yes"/><pitch><step>D</step><octave>5</octave></pitch><voice>1</voice><type>eighth</type></note>
      <note>
        <pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type>
        <lyric number="2"><syllabic>single</syllabic><text>Two</text></lyric>
        <lyric number="4"><syllabic>single</syllabic><text>Four</text></lyric>
      </note>
    </measure>
  </part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");

    for use_jianpu in [false, true] {
        let mode = if use_jianpu { "jianpu" } else { "staff" };
        let svg = scorelib::render_score_to_svg(&score, Some(700.0), None, use_jianpu, 0);
        assert_eq!(svg.matches(">Two<").count(), 1, "{mode}: verse 2 missing");
        assert_eq!(svg.matches(">Four<").count(), 1, "{mode}: verse 4 missing");

        // Verses 2 and 4 should sit on adjacent lyric lines (16px apart), not 32px apart.
        let y_of = |needle: &str| -> f64 {
            let start = svg.find(needle).expect("text present");
            let tail = &svg[..start];
            let y_at = tail.rfind(" y=\"").expect("y attr") + 4;
            let rest = &tail[y_at..];
            rest[..rest.find('"').unwrap()].parse().unwrap()
        };
        let dy = (y_of(">Four<") - y_of(">Two<")).abs();
        assert!(
            (dy - 16.0).abs() < 0.5,
            "{mode}: sparse verses 2 & 4 should be adjacent (16px), got {dy}"
        );
        if use_jianpu {
            // Both grace note (D=2) and main note (C=1) must be present.
            assert!(svg.contains(">2<"), "jianpu: grace note D (2) missing");
            assert!(svg.contains(">1<"), "jianpu: main note C (1) missing");
        }
    }
}

/// Piano (staves 1 & 2), trumpet (staff 3), sax (staff 4) in one score. Each part's note carries a
/// unique lyric so rendered text shows which notes survived each staff selection.
#[test]
fn render_multi_instrument_global_staff_selection_in_staff_and_jianpu() {
    let attrs_piano = "<attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><staves>2</staves><clef number=\"1\"><sign>G</sign><line>2</line></clef><clef number=\"2\"><sign>F</sign><line>4</line></clef></attributes>";
    let attrs_single = "<attributes><divisions>1</divisions><key><fifths>0</fifths></key><time><beats>4</beats><beat-type>4</beat-type></time><clef><sign>G</sign><line>2</line></clef></attributes>";
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<score-partwise version=\"3.1\">
<part-list>
  <score-part id=\"P1\"><part-name>Piano</part-name></score-part>
  <score-part id=\"P2\"><part-name>Brass</part-name></score-part>
  <score-part id=\"P3\"><part-name>Woodwind</part-name></score-part>
</part-list>
<part id=\"P1\"><measure number=\"1\">{attrs_piano}
  <note><pitch><step>C</step><octave>5</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type><staff>1</staff><lyric number=\"1\"><syllabic>single</syllabic><text>ZqPnTop</text></lyric></note>
  <backup><duration>4</duration></backup>
  <note><pitch><step>C</step><octave>3</octave></pitch><duration>4</duration><voice>5</voice><type>whole</type><staff>2</staff><lyric number=\"1\"><syllabic>single</syllabic><text>ZqPnBot</text></lyric></note>
</measure></part>
<part id=\"P2\"><measure number=\"1\">{attrs_single}
  <note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type><lyric number=\"1\"><syllabic>single</syllabic><text>ZqTrp</text></lyric></note>
</measure></part>
<part id=\"P3\"><measure number=\"1\">{attrs_single}
  <note><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>whole</type><lyric number=\"1\"><syllabic>single</syllabic><text>ZqSax</text></lyric></note>
</measure></part>
</score-partwise>"
    );
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");

    for use_jianpu in [false, true] {
        let mode = if use_jianpu { "jianpu" } else { "staff" };
        let has = |svg: &str, s: &str| svg.matches(&format!(">{s}<")).count();

        // Pianist: staves 1 and 2 → both hands, no trumpet or sax.
        let svg = scorelib::render_score_to_svg(&score, Some(700.0), Some(&[1, 2]), use_jianpu, 0);
        assert_eq!(has(&svg, "ZqPnTop"), 1, "{mode} 1,2: piano top missing");
        assert_eq!(has(&svg, "ZqPnBot"), 1, "{mode} 1,2: piano bottom missing");
        assert_eq!(has(&svg, "ZqTrp"), 0, "{mode} 1,2: trumpet leaked in");
        assert_eq!(has(&svg, "ZqSax"), 0, "{mode} 1,2: sax leaked in");

        // Trumpet: staff 3 only.
        let svg = scorelib::render_score_to_svg(&score, Some(700.0), Some(&[3]), use_jianpu, 0);
        assert_eq!(has(&svg, "ZqTrp"), 1, "{mode} 3: trumpet missing");
        assert_eq!(has(&svg, "ZqPnTop") + has(&svg, "ZqPnBot") + has(&svg, "ZqSax"), 0, "{mode} 3: other parts leaked in");

        // Sax: staff 4 only.
        let svg = scorelib::render_score_to_svg(&score, Some(700.0), Some(&[4]), use_jianpu, 0);
        assert_eq!(has(&svg, "ZqSax"), 1, "{mode} 4: sax missing");
        assert_eq!(has(&svg, "ZqPnTop") + has(&svg, "ZqPnBot") + has(&svg, "ZqTrp"), 0, "{mode} 4: other parts leaked in");
    }
}

/// A full-measure rest in 3/4 written as `<rest/><duration>72</duration>` (no `measure="yes"`,
/// no `<type>`, no `<dot/>`, as in Chopin Trois Valses M1–M4 staff 2) must render as:
/// - Staff mode: a centered whole rest (14x5 rectangle hanging from the 4th line), not a quarter rest.
/// - Jianpu mode: `0 - -` (one `0` plus two duration dashes for the 3 beats), not `0 -`.
#[test]
fn render_three_four_untyped_measure_rest_in_staff_and_jianpu() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>24</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>3</beats><beat-type>4</beat-type></time>
      <clef><sign>F</sign><line>4</line></clef>
    </attributes>
    <note><rest/><duration>72</duration><voice>1</voice></note>
  </measure>
</part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");

    let staff_svg = scorelib::render_score_to_svg(&score, Some(600.0), None, false, 0);
    assert!(
        staff_svg.contains(r#"width="14.0" height="5.0""#),
        "staff mode must render untyped 3/4 full-measure rest as a whole-rest rectangle"
    );

    let jianpu_svg = scorelib::render_score_to_svg(&score, Some(600.0), None, true, 0);
    // Per GB/T 46845—2025 §6.3.7.2 & §6.3.8.6(d), rests never use dashes:
    // a 3-beat measure rest in 3/4 is rendered as three quarter rests `0 0 0`.
    let zero_count = extract_jianpu_digit_coords(&jianpu_svg, "0").len();
    assert_eq!(
        zero_count, 3,
        "jianpu mode must render three quarter rests (`0 0 0`) for a 3-beat measure rest, got {zero_count}"
    );
    let dash_lines = jianpu_svg
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="1.8""#))
        .count();
    assert_eq!(
        dash_lines, 0,
        "jianpu mode must not draw dashes on rests (GB/T 46845 §6.3.7.2), got {dash_lines}"
    );
}

/// A secondary voice's rests that fall while a primary-voice pitched note on the same staff is
/// already sustaining (as in Chopin Trois Valses M81 staff 1: dotted half in voice 1 + quarter rest
/// and half rest in voice 2) must not render as `0 -` on top of the sustaining note's dashes.
#[test]
fn render_jianpu_suppresses_secondary_rest_during_sustaining_note() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>24</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>3</beats><beat-type>4</beat-type></time>
      <clef><sign>G</sign><line>2</line></clef>
    </attributes>
    <note><pitch><step>F</step><octave>5</octave></pitch><duration>72</duration><voice>1</voice><type>half</type><dot/></note>
    <backup><duration>72</duration></backup>
    <note><rest/><duration>24</duration><voice>2</voice><type>quarter</type></note>
    <note><rest/><duration>48</duration><voice>2</voice><type>half</type></note>
  </measure>
</part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");
    let jianpu_svg = scorelib::render_score_to_svg(&score, Some(600.0), None, true, 0);

    assert!(jianpu_svg.contains(">4<"), "jianpu must render F5 as scale degree 4");
    assert!(
        !jianpu_svg.contains(">0<"),
        "jianpu must not draw a secondary-voice rest `0` while F5 is sustaining across all 3 beats"
    );
    let dash_lines = jianpu_svg
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="1.8""#))
        .count();
    assert_eq!(
        dash_lines, 2,
        "jianpu must draw exactly 2 dashes (`4 - -`) for the 3-beat dotted half, got {dash_lines}"
    );
}

#[test]
fn render_unbreakable_svg() {
    let path = sheetmusic_dir().join("unbreakable.musicxml");
    let score = parse_file(&path).expect("Failed to parse unbreakable.musicxml");

    assert_eq!(score.parts.len(), 5, "Expected 5 parts (Soprano, Alto, Violin, Cello, Piano)");
    for part in &score.parts {
        assert_eq!(part.measures.len(), 48, "Expected 48 measures in part {}", part.name);
    }

    let svg = render_score_to_svg(&score, None, None, false, 0);
    assert!(svg.starts_with("<svg"), "Output should be SVG");
    assert!(svg.contains("</svg>"), "SVG should be closed");
    assert!(svg.contains("Unbreakable"), "SVG should contain English title");
    assert!(svg.contains("坚"), "SVG should contain Chinese lyrics (Soprano)");
    assert!(svg.contains("听"), "SVG should contain distinct Chinese lyrics (Alto)");
    assert!(svg.contains("Through"), "SVG should contain English lyrics (Soprano)");
    assert!(svg.contains("Hear"), "SVG should contain distinct English lyrics (Alto)");
    assert!(svg.contains(">mf<"), "SVG should render dynamics (mf)");
    assert!(svg.contains(">Em<"), "SVG should render Piano chord symbols (Em)");
    assert!(svg.contains(">Soprano<"), "SVG should render full part name on first system");
    assert!(svg.contains(">S.<"), "SVG should render abbreviated part name on continuation systems");
    assert!(svg.contains("<ellipse"), "SVG should contain noteheads");

    let out = output_dir().join("unbreakable.svg");
    std::fs::write(&out, &svg).expect("Failed to write unbreakable.svg");

    let svg_phone = render_score_to_svg(&score, Some(390.0), None, false, 0);
    assert!(svg_phone.starts_with("<svg"));
    let out_phone = output_dir().join("unbreakable-phone.svg");
    std::fs::write(&out_phone, &svg_phone).expect("Failed to write unbreakable-phone.svg");

    println!("✓ Rendered unbreakable.svg ({} bytes, phone {} bytes)", svg.len(), svg_phone.len());
}

#[test]
fn render_lord_in_his_holy_temple_jianpu() {
    let path = sheetmusic_dir().join("主在圣殿中.mxl");
    let score = parse_file(&path).expect("Failed to parse 主在圣殿中.mxl");
    let svg = render_score_to_svg(&score, Some(820.0), None, true, 0);
    let out = output_dir().join("lord-in-his-holy-temple-jianpu.svg");
    std::fs::write(&out, &svg).expect("write svg");
    assert!(svg.starts_with("<svg"));
    // Measure 5 has eighth notes in all 4 stacked SATB voices (Soprano, Alto, Tenor, Bass);
    // each voice must get its own eighth-note underline (stroke-width="1.5").
    let underline_count = svg
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="1.5""#))
        .count();
    assert!(
        underline_count >= 4,
        "expected at least 4 eighth-note underlines (one per stacked SATB voice in M5), got {underline_count}"
    );
    // No duration dash (stroke-width="1.8") may spill past the right edge of its measure / page.
    for line in svg.lines().filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="1.8""#)) {
        if let Some(p) = line.find("x2=\"") {
            let rest = &line[p + 4..];
            if let Some(e) = rest.find('"') {
                let x2: f64 = rest[..e].parse().unwrap_or(0.0);
                assert!(x2 <= 790.5, "duration dash spilled past right margin: {line}");
            }
        }
    }
}

/// Extract `(x, y)` pairs for `<text ...>>{digit}<` jianpu numerals (font-size="22").
fn extract_jianpu_digit_coords(svg: &str, digit: &str) -> Vec<(f64, f64)> {
    let needle = format!(">{digit}</text>");
    let mut out = Vec::new();
    for line in svg.lines() {
        if !line.contains("<text ") || !line.contains(r#"font-size="22""#) || !line.contains(&needle) {
            continue;
        }
        let parse_attr = |name: &str| -> Option<f64> {
            let pat = format!(r#"{name}=""#);
            let p = line.find(&pat)? + pat.len();
            let rest = &line[p..];
            let e = rest.find('"')?;
            rest[..e].parse().ok()
        };
        if let (Some(x), Some(y)) = (parse_attr("x"), parse_attr("y")) {
            out.push((x, y));
        }
    }
    out
}

/// Extract `(mid_x, y)` pairs for jianpu duration dashes (`stroke-width="1.8"`).
fn extract_jianpu_dash_coords(svg: &str) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for line in svg.lines() {
        if !line.contains("<line ") || !line.contains(r#"stroke-width="1.8""#) {
            continue;
        }
        let parse_attr = |name: &str| -> Option<f64> {
            let pat = format!(r#"{name}=""#);
            let p = line.find(&pat)? + pat.len();
            let rest = &line[p..];
            let e = rest.find('"')?;
            rest[..e].parse().ok()
        };
        if let (Some(x1), Some(x2), Some(y1)) = (parse_attr("x1"), parse_attr("x2"), parse_attr("y1")) {
            out.push(((x1 + x2) / 2.0, y1));
        }
    }
    out
}

/// Multi-voice jianpu: each voice must stay on its own horizontal row across the measure and
/// draw its own duration dashes on that row — even when only one voice attacks on a beat
/// (e.g. a whole note in voice 1 over two half notes in voice 2, like measure 9 of 主在圣殿中).
#[test]
fn render_jianpu_multi_voice_keeps_voice_lanes_and_per_voice_dashes() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<part-list><score-part id="P1"><part-name>Choir</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>4</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>4</beats><beat-type>4</beat-type></time>
      <clef><sign>G</sign><line>2</line></clef>
    </attributes>
    <note><pitch><step>D</step><octave>4</octave></pitch><duration>16</duration><voice>1</voice><type>whole</type></note>
    <backup><duration>16</duration></backup>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>8</duration><voice>2</voice><type>half</type></note>
    <note><pitch><step>B</step><octave>3</octave></pitch><duration>8</duration><voice>2</voice><type>half</type></note>
  </measure>
</part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");
    let svg = scorelib::render_score_to_svg(&score, Some(600.0), None, true, 0);

    let d2 = extract_jianpu_digit_coords(&svg, "2");
    let d1 = extract_jianpu_digit_coords(&svg, "1");
    let d7 = extract_jianpu_digit_coords(&svg, "7");
    let dashes = extract_jianpu_dash_coords(&svg);

    assert_eq!(d2.len(), 1, "expected voice-1 whole note 2");
    assert_eq!(d1.len(), 1, "expected voice-2 first half note 1");
    assert_eq!(d7.len(), 1, "expected voice-2 second half note 7");

    let y_v1 = d2[0].1;
    let y_v2 = d1[0].1;
    assert!(y_v1 < y_v2 - 20.0, "voice 1 ({y_v1}) must sit cleanly above voice 2 ({y_v2})");
    assert!(
        (d7[0].1 - y_v2).abs() < 0.5,
        "voice-2 beat-3 note `7` (y={}) must stay on voice 2's row (y={y_v2}), not jump to center",
        d7[0].1
    );

    // Voice 1 whole note gets 3 dashes on y_v1; voice 2's two half notes get 2 dashes on y_v2.
    let v1_dashes: Vec<_> = dashes.iter().filter(|&&(_, y)| (y - y_v1).abs() < 0.5).collect();
    let v2_dashes: Vec<_> = dashes.iter().filter(|&&(_, y)| (y - y_v2).abs() < 0.5).collect();
    assert_eq!(v1_dashes.len(), 3, "expected 3 dashes on voice 1 row, got {v1_dashes:?}");
    assert_eq!(v2_dashes.len(), 2, "expected 2 dashes on voice 2 row, got {v2_dashes:?}");

    // None of the dashes may collide with `7` at (d7[0].0, d7[0].1).
    for &(dx, dy) in &dashes {
        let same_spot = (dx - d7[0].0).abs() < 10.0 && (dy - d7[0].1).abs() < 10.0;
        assert!(!same_spot, "dash at ({dx}, {dy}) collides with note `7` at {:?}", d7[0]);
    }
}

/// Same-voice chords in jianpu must still stack vertically (highest pitch on top), both in a
/// single-voice staff and inside a voice's band on a multi-voice staff.
#[test]
fn render_jianpu_same_voice_chords_stack_vertically() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>4</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>4</beats><beat-type>4</beat-type></time>
      <clef><sign>G</sign><line>2</line></clef>
    </attributes>
    <note><pitch><step>G</step><octave>4</octave></pitch><duration>8</duration><voice>1</voice><type>half</type></note>
    <note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>8</duration><voice>1</voice><type>half</type></note>
    <note><pitch><step>F</step><octave>4</octave></pitch><duration>8</duration><voice>1</voice><type>half</type></note>
    <backup><duration>16</duration></backup>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>16</duration><voice>2</voice><type>whole</type></note>
  </measure>
</part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");
    let svg = scorelib::render_score_to_svg(&score, Some(600.0), None, true, 0);

    let d5 = extract_jianpu_digit_coords(&svg, "5");
    let d3 = extract_jianpu_digit_coords(&svg, "3");
    let d4 = extract_jianpu_digit_coords(&svg, "4");
    let d1 = extract_jianpu_digit_coords(&svg, "1");

    assert_eq!((d5.len(), d3.len(), d4.len(), d1.len()), (1, 1, 1, 1));
    // Voice 1 chord (G4=5 over E4=3) stacks vertically above voice 2 (C4=1) with no overlap.
    assert!(d5[0].1 < d3[0].1 - 20.0, "chord top 5 ({}) must be above chord bottom 3 ({})", d5[0].1, d3[0].1);
    assert!(d3[0].1 < d1[0].1 - 20.0, "voice 1 chord bottom 3 ({}) must be above voice 2 note 1 ({})", d3[0].1, d1[0].1);
    // Voice 1 single note F4=4 stays centered within voice 1's band (strictly above voice 2).
    assert!(d4[0].1 < d1[0].1 - 20.0, "voice 1 single note 4 ({}) must stay above voice 2 ({})", d4[0].1, d1[0].1);
}

/// Multi-voice jianpu rests: when active voices rest at the same beat (like M6/M10 of 主在圣殿中),
/// each voice must render its own `0` on its own lane instead of collapsing into one centered `0`.
#[test]
fn render_jianpu_multi_voice_rests_stay_on_voice_lanes() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<part-list><score-part id="P1"><part-name>Choir</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>4</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>4</beats><beat-type>4</beat-type></time>
      <clef><sign>G</sign><line>2</line></clef>
    </attributes>
    <note><pitch><step>E</step><octave>4</octave></pitch><duration>8</duration><voice>1</voice><type>half</type></note>
    <note><rest/><duration>4</duration><voice>1</voice><type>quarter</type></note>
    <note><pitch><step>G</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>quarter</type></note>
    <backup><duration>16</duration></backup>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>8</duration><voice>2</voice><type>half</type></note>
    <note><rest/><duration>4</duration><voice>2</voice><type>quarter</type></note>
    <note><pitch><step>D</step><octave>4</octave></pitch><duration>4</duration><voice>2</voice><type>quarter</type></note>
  </measure>
</part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");
    let svg = scorelib::render_score_to_svg(&score, Some(600.0), None, true, 0);

    let d3 = extract_jianpu_digit_coords(&svg, "3");
    let d1 = extract_jianpu_digit_coords(&svg, "1");
    let d0 = extract_jianpu_digit_coords(&svg, "0");

    assert_eq!(d3.len(), 1);
    assert_eq!(d1.len(), 1);
    assert_eq!(d0.len(), 2, "expected one `0` rest per active voice, got {d0:?}");

    let y_v1 = d3[0].1;
    let y_v2 = d1[0].1;
    let has_v1_rest = d0.iter().any(|&(_, y)| (y - y_v1).abs() < 0.5);
    let has_v2_rest = d0.iter().any(|&(_, y)| (y - y_v2).abs() < 0.5);
    assert!(has_v1_rest, "expected rest `0` on voice 1 row ({y_v1}), got {d0:?}");
    assert!(has_v2_rest, "expected rest `0` on voice 2 row ({y_v2}), got {d0:?}");
}

/// On a grand-staff part (2 staves), lyrics attached to staff 1 must render between staff 1
/// and staff 2, while distinct lyrics attached to staff 2 must render below staff 2.
#[test]
fn render_grand_staff_lyrics_between_staves_and_below_staff2() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>SATB</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes>
        <divisions>1</divisions>
        <key><fifths>0</fifths></key>
        <time><beats>4</beats><beat-type>4</beat-type></time>
        <staves>2</staves>
        <clef number="1"><sign>G</sign><line>2</line></clef>
        <clef number="2"><sign>F</sign><line>4</line></clef>
      </attributes>
      <note>
        <pitch><step>D</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>half</type><stem>down</stem><staff>1</staff>
        <lyric number="1"><syllabic>single</syllabic><text>Upper</text></lyric>
      </note>
      <backup><duration>4</duration></backup>
      <note>
        <pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>5</voice><type>half</type><stem>up</stem><staff>2</staff>
        <lyric number="1"><syllabic>single</syllabic><text>Lower</text></lyric>
      </note>
    </measure>
  </part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");
    let svg = scorelib::render_score_to_svg(&score, Some(700.0), None, false, 0);

    // Collect full-width horizontal staff line y coordinates (5 lines for staff 1, 5 lines for staff 2),
    // excluding short ledger lines.
    let mut staff_line_ys: Vec<f64> = svg
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r##"stroke="#555555""##) && l.contains(r#"stroke-width="0.8""#))
        .filter_map(|l| {
            let x1_p = l.find("x1=\"")? + 4;
            let x1_e = l[x1_p..].find('"')? + x1_p;
            let x2_p = l.find("x2=\"")? + 4;
            let x2_e = l[x2_p..].find('"')? + x2_p;
            let x1: f64 = l[x1_p..x1_e].parse().ok()?;
            let x2: f64 = l[x2_p..x2_e].parse().ok()?;
            if (x2 - x1).abs() < 100.0 { return None; }
            let y1_pos = l.find("y1=\"")? + 4;
            let y1_end = l[y1_pos..].find('"')? + y1_pos;
            l[y1_pos..y1_end].parse::<f64>().ok()
        })
        .collect();
    staff_line_ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert!(staff_line_ys.len() >= 10, "expected 10 staff lines for 2 staves, got {}", staff_line_ys.len());
    let staff1_bottom = staff_line_ys[4];
    let staff2_top = staff_line_ys[5];
    let staff2_bottom = staff_line_ys[9];

    let y_of = |needle: &str| -> f64 {
        let start = svg.find(needle).expect("text present");
        let tail = &svg[..start];
        let y_at = tail.rfind(" y=\"").expect("y attr") + 4;
        let rest = &tail[y_at..];
        rest[..rest.find('"').unwrap()].parse().unwrap()
    };
    let upper_y = y_of(">Upper<");
    let lower_y = y_of(">Lower<");

    // D4 stem-down on staff 1 reaches staff1_bottom + 5 + 24 = staff1_bottom + 29.
    // C4 stem-up on staff 2 reaches staff2_top - 10 - 24 = staff2_top - 34.
    // Staff 1 lyric must sit cleanly between those two stem tips with no overlap!
    let staff1_stem_bottom = staff1_bottom + 29.0;
    let staff2_stem_top = staff2_top - 34.0;
    assert!(
        upper_y > staff1_stem_bottom + 8.0 && upper_y < staff2_stem_top - 8.0,
        "staff 1 lyric ({upper_y}) must clear staff 1 down-stem ({staff1_stem_bottom}) and staff 2 up-stem ({staff2_stem_top})"
    );
    assert!(
        lower_y > staff2_bottom,
        "staff 2 lyric ({lower_y}) must sit below staff 2 bottom ({staff2_bottom})"
    );
}

/// Two voices on the same staff at the same beat playing adjacent scale notes (a diatonic 2nd)
/// must offset the lower voice horizontally to the right so noteheads don't overlap, whereas
/// non-colliding intervals (like a 3rd) stay aligned at the same x.
#[test]
fn render_multi_voice_second_offsets_lower_notehead() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="4.0">
  <part-list><score-part id="P1"><part-name>Voice</part-name></score-part></part-list>
  <part id="P1">
    <measure number="1">
      <attributes>
        <divisions>2</divisions>
        <key><fifths>0</fifths></key>
        <time><beats>4</beats><beat-type>4</beat-type></time>
        <staves>1</staves>
        <clef number="1"><sign>G</sign><line>2</line></clef>
      </attributes>
      <!-- Voice 1: E4 whole -->
      <note>
        <pitch><step>E</step><octave>4</octave></pitch><duration>8</duration><voice>1</voice><type>whole</type><staff>1</staff>
      </note>
      <backup><duration>8</duration></backup>
      <!-- Voice 2: D4 half (2nd below E4) + C4 half -->
      <note>
        <pitch><step>D</step><octave>4</octave></pitch><duration>4</duration><voice>2</voice><type>half</type><stem>down</stem><staff>1</staff>
      </note>
      <note>
        <pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>2</voice><type>half</type><stem>down</stem><staff>1</staff>
      </note>
    </measure>
    <measure number="2">
      <!-- Non-colliding 3rd: E4 + C4 on beat 1 -->
      <note>
        <pitch><step>E</step><octave>4</octave></pitch><duration>8</duration><voice>1</voice><type>whole</type><staff>1</staff>
      </note>
      <backup><duration>8</duration></backup>
      <note>
        <pitch><step>C</step><octave>4</octave></pitch><duration>8</duration><voice>2</voice><type>whole</type><staff>1</staff>
      </note>
    </measure>
  </part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");
    let svg = scorelib::render_score_to_svg(&score, Some(700.0), None, false, 0);

    // Extract (cx, cy) of all notehead ellipses in emission order:
    // M1: [0]=E4 (voice 1), [1]=D4 (voice 2, beat 1), [2]=C4 (voice 2, beat 3)
    // M2: [3]=E4 (voice 1), [4]=C4 (voice 2, beat 1)
    let ellipses: Vec<(f64, f64)> = svg
        .lines()
        .filter(|l| l.contains("<ellipse "))
        .filter_map(|l| {
            let cx_p = l.find("cx=\"")? + 4;
            let cx_e = l[cx_p..].find('"')? + cx_p;
            let cy_p = l.find("cy=\"")? + 4;
            let cy_e = l[cy_p..].find('"')? + cy_p;
            Some((l[cx_p..cx_e].parse::<f64>().ok()?, l[cy_p..cy_e].parse::<f64>().ok()?))
        })
        .collect();
    assert_eq!(ellipses.len(), 5, "expected 5 noteheads, got {:?}", ellipses);

    let (e4_m1_x, e4_m1_y) = ellipses[0];
    let (d4_m1_x, d4_m1_y) = ellipses[1];
    assert!((d4_m1_y - e4_m1_y - 5.0).abs() < 0.5, "D4 should be 5px below E4");
    assert!(
        d4_m1_x - e4_m1_x >= 9.0 && d4_m1_x - e4_m1_x <= 12.0,
        "D4 (2nd below E4) must be offset right by ~1 notehead width; got E4.x={e4_m1_x}, D4.x={d4_m1_x}"
    );

    let (e4_m2_x, _) = ellipses[3];
    let (c4_m2_x, _) = ellipses[4];
    assert!(
        (c4_m2_x - e4_m2_x).abs() < 0.5,
        "C4 (3rd below E4) should stay aligned at same x; got E4.x={e4_m2_x}, C4.x={c4_m2_x}"
    );
}

/// Render every real `.mxl` and `.musicxml` score in `sheetmusic/` across desktop & phone widths,
/// staff & jianpu modes, staff selections, transpositions, and playback map generation — verifying
/// no panics, no NaN/inf coordinates, and valid SVG/JSON output on all real-world scores.
#[test]
fn render_all_sheetmusic_corpus_matrix() {
    let dir = sheetmusic_dir();
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("read sheetmusic dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            matches!(
                p.extension().and_then(|s| s.to_str()),
                Some("mxl") | Some("musicxml") | Some("xml")
            )
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "expected sheetmusic files");

    let mut total_renders = 0usize;
    for path in &files {
        let name = path.file_name().unwrap().to_string_lossy();
        let score = parse_file(path).unwrap_or_else(|e| panic!("Failed to parse {name}: {e}"));

        // Skip huge 506-measure Chopin on the full matrix (it has its own dedicated tests)
        // except for one staff + phone check so the test suite stays fast.
        let configs: Vec<(Option<f64>, Option<&[usize]>, bool, i32)> = if score.measure_count() > 100 {
            vec![
                (Some(820.0), None, false, 0),
                (Some(390.0), Some(&[1][..]), false, 0),
            ]
        } else {
            vec![
                (Some(820.0), None, false, 0),
                (Some(390.0), None, false, 0),
                (Some(820.0), None, true, 0),
                (Some(390.0), None, true, 0),
                (Some(820.0), Some(&[1][..]), false, 0),
                (Some(820.0), Some(&[2][..]), false, 0),
                (Some(820.0), None, false, 3),
            ]
        };

        for (width, staves, use_jianpu, transpose) in configs {
            let svg = render_score_to_svg(&score, width, staves, use_jianpu, transpose);
            assert!(
                svg.starts_with("<svg") && svg.contains("</svg>"),
                "{name} (w={width:?}, staves={staves:?}, jianpu={use_jianpu}, tr={transpose}): invalid SVG"
            );
            assert!(
                !svg.contains("NaN") && !svg.contains("inf"),
                "{name} (w={width:?}, staves={staves:?}, jianpu={use_jianpu}, tr={transpose}): NaN/inf in SVG"
            );
            total_renders += 1;
        }

        // Also verify playback map matches layout cleanly with finite coordinates.
        let map = scorelib::generate_playback_map(&score, Some(390.0), None, false);
        assert!(!map.systems.is_empty(), "{name}: playback map has no systems");
        for sys in &map.systems {
            assert!(
                sys.y.is_finite() && sys.height.is_finite() && sys.height > 0.0,
                "{name}: invalid system geometry y={} height={}",
                sys.y, sys.height
            );
        }
    }
    println!("✓ Corpus matrix passed: {} files, {} SVG renders verified", files.len(), total_renders);
}

// ═══════════════════════════════════════════════════════════════════════
// GB/T 46845—2025 Jianpu conformance tests
// ═══════════════════════════════════════════════════════════════════════

#[test]
fn render_jianpu_gbt46845_underlines_break_at_beat_boundaries() {
    // 4/4 measure with 8 eighth notes -> must draw 4 separate underline beams (1 per beat),
    // NOT a single continuous bar-spanning underline (§6.3.13.4a, §5.11.2.3b).
    let xml_44 = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<part-list><score-part id="P1"><part-name>Flute</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>2</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>4</beats><beat-type>4</beat-type></time>
      <clef><sign>G</sign><line>2</line></clef>
    </attributes>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>
    <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>
    <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>
    <note><pitch><step>F</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>
    <note><pitch><step>G</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>
    <note><pitch><step>A</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>
    <note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>
    <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>
  </measure>
</part>
</score-partwise>"#;
    let score_44 = scorelib::parse_bytes(xml_44.as_bytes(), Some("musicxml")).expect("parse 4/4");
    let svg_44 = render_score_to_svg(&score_44, Some(600.0), None, true, 0);
    // Jianpu underlines are horizontal <line> elements with stroke-width="1.5".
    let underline_count_44 = svg_44
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="1.5""#))
        .count();
    assert_eq!(
        underline_count_44, 4,
        "4/4 with 8 eighth notes must produce 4 beat-grouped underlines, got {underline_count_44}"
    );

    // 6/8 measure with 6 eighth notes -> 2 compound beats of 3 eighths (§6.3.13.5).
    let xml_68 = xml_44
        .replace("<beats>4</beats><beat-type>4</beat-type>", "<beats>6</beats><beat-type>8</beat-type>")
        .replace("<note><pitch><step>B</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>\n    <note><pitch><step>C</step><octave>5</octave></pitch><duration>1</duration><voice>1</voice><type>eighth</type></note>", "");
    let score_68 = scorelib::parse_bytes(xml_68.as_bytes(), Some("musicxml")).expect("parse 6/8");
    let svg_68 = render_score_to_svg(&score_68, Some(600.0), None, true, 0);
    let underline_count_68 = svg_68
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="1.5""#))
        .count();
    assert_eq!(
        underline_count_68, 2,
        "6/8 with 6 eighth notes must produce 2 compound-beat underlines, got {underline_count_68}"
    );
}

#[test]
fn render_jianpu_gbt46845_long_rests_and_measure_scoped_accidentals() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<part-list><score-part id="P1"><part-name>Violin</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>4</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>4</beats><beat-type>4</beat-type></time>
      <clef><sign>G</sign><line>2</line></clef>
    </attributes>
    <note><rest/><duration>8</duration><voice>1</voice><type>half</type></note>
    <note><rest/><duration>8</duration><voice>1</voice><type>half</type></note>
  </measure>
  <measure number="2">
    <note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>quarter</type></note>
    <note><pitch><step>F</step><alter>1</alter><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>quarter</type></note>
    <note><pitch><step>F</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>quarter</type></note>
    <note><pitch><step>B</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><type>quarter</type></note>
  </measure>
</part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");
    let svg = render_score_to_svg(&score, Some(700.0), None, true, 0);

    // Measure 1: two half rests -> 4 quarter-rest `0` digits, 0 dashes (§6.3.7.2).
    assert_eq!(extract_jianpu_digit_coords(&svg, "0").len(), 4, "two half rests must draw four `0`s");
    assert_eq!(extract_jianpu_dash_coords(&svg).len(), 0, "rests must never draw dashes");

    // Measure 2: F#4, F#4, F4, B4:
    // - Sharp uses 4 lines with stroke-width="0.9"; Natural uses 2 vertical lines (0.9) + 2 crossbars (1.125).
    // - Second F#4 suppresses redundant sharp (§6.2.5.4a); F4 gets natural sign (`♮`); B4 has no flat (§6.2.2).
    let natural_crossbars = svg
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="1.1""#))
        .count();
    assert_eq!(natural_crossbars, 2, "cancelling F#4 -> F4 in same measure must draw one natural sign (2 crossbars)");
    // B4 (major 7th) must not draw a flat path (`<path ... stroke="#000000" stroke-width="1.5"`).
    assert!(
        !svg.contains(r#"stroke-width="1.5" />"#) || svg.matches(r#"<path d="M"#).count() == 0,
        "B4 in C major must not have a flat accidental"
    );
}

#[test]
fn render_jianpu_gbt46845_grace_note_16th_and_grand_staff_per_staff_barlines() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>4</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>4</beats><beat-type>4</beat-type></time>
      <staves>2</staves>
      <clef number="1"><sign>G</sign><line>2</line></clef>
      <clef number="2"><sign>F</sign><line>4</line></clef>
    </attributes>
    <note><grace/><pitch><step>D</step><octave>5</octave></pitch><voice>1</voice><type>16th</type><staff>1</staff></note>
    <note><pitch><step>C</step><octave>5</octave></pitch><duration>16</duration><voice>1</voice><type>whole</type><staff>1</staff></note>
    <backup><duration>16</duration></backup>
    <note><pitch><step>C</step><octave>3</octave></pitch><duration>16</duration><voice>2</voice><type>whole</type><staff>2</staff></note>
  </measure>
</part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");
    let svg = render_score_to_svg(&score, Some(700.0), None, true, 0);

    // Grace note has 2 underlines (16th, stroke-width="0.8") + elbow slur path (stroke-width="0.9") (§7.5.2.1).
    let grace_underlines = svg
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="0.8""#))
        .count();
    assert_eq!(grace_underlines, 2, "grace note must have 2 underlines (16th note, §7.5.2.1)");
    assert!(
        svg.contains(r#"stroke-width="0.9""#) && svg.contains(" Q"),
        "grace note must include an elbow-curved slur path toward the principal note (§7.5.2.1)"
    );

    // Grand staff in jianpu draws the uniform winged bracket (`[`) and individual per-staff barlines
    // at digit-matched height (26px, NOT spanning across both staves, §5.2.4b–c).
    assert!(svg.contains(r#"width="3.6""#), "grand staff jianpu must render winged left bracket");
    let mut barline_heights = Vec::new();
    for line in svg.lines() {
        if line.contains("<line ") && line.contains(r##"stroke="#1a1a1a""##) && line.contains(r#"stroke-width="1.0""#) {
            let parse_attr = |name: &str| -> Option<f64> {
                let pat = format!(r#"{name}=""#);
                let p = line.find(&pat)? + pat.len();
                let rest = &line[p..];
                rest[..rest.find('"')?].parse().ok()
            };
            if let (Some(x1), Some(x2), Some(y1), Some(y2)) = (parse_attr("x1"), parse_attr("x2"), parse_attr("y1"), parse_attr("y2")) {
                if (x1 - x2).abs() < 0.1 {
                    barline_heights.push((x1, (y2 - y1).abs()));
                }
            }
        }
    }
    // Rightmost barlines should be 2 separate ~26px lines (one per staff), not one ~118px line.
    let max_x = barline_heights.iter().map(|b| b.0).fold(0.0_f64, f64::max);
    let right_bars: Vec<f64> = barline_heights.iter().filter(|b| (b.0 - max_x).abs() < 1.0).map(|b| b.1).collect();
    assert_eq!(right_bars.len(), 2, "grand staff jianpu must draw 2 separate per-staff right barlines (§5.2.4c)");
    for h in right_bars {
        assert!((h - 26.0).abs() < 1.0, "each jianpu barline height should match digit height (~26px), got {h}");
    }
}

#[test]
fn render_unbreakable_staff5_jianpu_no_overlapping_systems() {
    let path = sheetmusic_dir().join("unbreakable.musicxml");
    let score = parse_file(&path).expect("parse unbreakable.musicxml");
    let svg = render_score_to_svg(&score, Some(820.0), Some(&[5]), true, 0);
    assert!(svg.starts_with("<svg"));

    let out = output_dir().join("unbreakable-staff5-jianpu.svg");
    std::fs::write(&out, &svg).expect("Failed to write unbreakable-staff5-jianpu.svg");

    // Verify bracket spines (<rect ... width="3.6" ...>) never vertically overlap between systems.
    let mut bracket_spans: Vec<(f64, f64)> = Vec::new();
    for line in svg.lines() {
        if line.contains("<rect ") && line.contains(r#"width="3.6""#) {
            let parse_attr = |name: &str| -> Option<f64> {
                let pat = format!(r#"{name}=""#);
                let p = line.find(&pat)? + pat.len();
                let rest = &line[p..];
                rest[..rest.find('"')?].parse().ok()
            };
            if let (Some(y), Some(h)) = (parse_attr("y"), parse_attr("height")) {
                bracket_spans.push((y, y + h));
            }
        }
    }
    assert!(bracket_spans.len() >= 10, "expected multiple systems with brackets, got {}", bracket_spans.len());
    for pair in bracket_spans.windows(2) {
        let gap = pair[1].0 - pair[0].1;
        assert!(
            gap >= 30.0,
            "adjacent jianpu system brackets must not overlap or crowd (bottom={:.1}, next_top={:.1}, gap={:.1})",
            pair[0].1, pair[1].0, gap
        );
    }
}


#[test]
fn render_jianpu_time_signature_has_middle_dash() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<score-partwise version="3.1">
<part-list><score-part id="P1"><part-name>Violin</part-name></score-part></part-list>
<part id="P1">
  <measure number="1">
    <attributes>
      <divisions>1</divisions>
      <key><fifths>0</fifths></key>
      <time><beats>3</beats><beat-type>4</beat-type></time>
      <clef><sign>G</sign><line>2</line></clef>
    </attributes>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>
    <note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>
    <note><pitch><step>E</step><octave>4</octave></pitch><duration>1</duration><voice>1</voice><type>quarter</type></note>
  </measure>
</part>
</score-partwise>"#;
    let score = scorelib::parse_bytes(xml.as_bytes(), Some("musicxml")).expect("parse");

    // Jianpu: the time signature must include a short horizontal dash (stroke-width 1.6) between numerator and denominator.
    let jianpu = render_score_to_svg(&score, Some(700.0), None, true, 0);
    let dash_count = jianpu
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="1.6""#))
        .count();
    assert!(dash_count >= 1, "jianpu time signature must draw a middle dash");

    // Staff mode keeps its own staff middle line; no jianpu dash should appear.
    let staff = render_score_to_svg(&score, Some(700.0), None, false, 0);
    let staff_dash_count = staff
        .lines()
        .filter(|l| l.contains("<line ") && l.contains(r#"stroke-width="1.6""#))
        .count();
    assert_eq!(staff_dash_count, 0, "staff mode must not draw the jianpu time-signature dash");
}
