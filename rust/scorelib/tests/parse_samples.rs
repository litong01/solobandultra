//! Integration tests — parse the actual sample files in the sheetmusic/ directory.

use scorelib::{parse_file, Score};
use std::path::PathBuf;

/// Get the path to the sheetmusic directory (relative to workspace root).
fn sheetmusic_dir() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    // rust/scorelib -> ../../sheetmusic
    manifest_dir.join("../../sheetmusic")
}

// ─── Uncompressed MusicXML (.musicxml) ──────────────────────────────

#[test]
fn parse_auld_lang_syne_musicxml() {
    let path = sheetmusic_dir().join("auld-lang-syne.musicxml");
    let score = parse_file(&path).expect("Failed to parse auld-lang-syne.musicxml");

    assert_eq!(score.title.as_deref(), Some("Auld Lang Syne"));
    assert_eq!(score.parts.len(), 1);
    let part = &score.parts[0];
    assert!(
        part.measures.len() >= 16,
        "Expected 16+ measures, got {}",
        part.measures.len()
    );

    let first_attrs = part
        .measures
        .iter()
        .find_map(|m| m.attributes.as_ref())
        .expect("Score should have attributes");
    assert!(first_attrs.divisions.is_some());
    assert!(first_attrs.key.is_some());
    assert!(first_attrs.time.is_some());
    assert!(!first_attrs.clefs.is_empty());

    let total_notes: usize = part.measures.iter().map(|m| m.notes.len()).sum();
    assert!(total_notes > 20, "Expected 20+ notes, got {}", total_notes);
}

// ─── Compressed MXL (.mxl) ──────────────────────────────────────────

#[test]
fn parse_molihua_mxl() {
    let path = sheetmusic_dir().join("茉莉花.mxl");
    let score = parse_file(&path).expect("Failed to parse 茉莉花.mxl");

    assert_eq!(score.title.as_deref(), Some("茉莉花"));
    assert!(!score.parts.is_empty(), "Score should have at least one part");
    let part = &score.parts[0];
    assert!(!part.measures.is_empty(), "Part should have at least one measure");

    let first_attrs = part
        .measures
        .iter()
        .find_map(|m| m.attributes.as_ref())
        .expect("Score should have attributes somewhere");

    assert!(first_attrs.divisions.is_some(), "Should have divisions");
    assert!(first_attrs.key.is_some(), "Should have key signature");
    assert!(first_attrs.time.is_some(), "Should have time signature");

    let total_notes: usize = part.measures.iter().map(|m| m.notes.len()).sum();
    assert!(total_notes > 0, "Score should have notes, got {}", total_notes);
}

// ─── Compressed MXL (.mxl) — Chopin ─────────────────────────────

#[test]
fn parse_chopin_trois_valses_mxl() {
    let path = sheetmusic_dir().join("chopin-trois-valses.mxl");
    let score = parse_file(&path).expect("Failed to parse chopin-trois-valses.mxl");

    // Parts
    assert!(
        !score.parts.is_empty(),
        "Score should have at least one part"
    );

    let part = &score.parts[0];

    // Measures
    assert!(
        !part.measures.is_empty(),
        "Part should have at least one measure"
    );

    // First measure with attributes should have time and key signatures
    let first_attrs = part
        .measures
        .iter()
        .find_map(|m| m.attributes.as_ref())
        .expect("Score should have attributes somewhere");

    assert!(first_attrs.divisions.is_some(), "Should have divisions");
    assert!(first_attrs.key.is_some(), "Should have key signature");
    assert!(first_attrs.time.is_some(), "Should have time signature");

    // Should have notes
    let total_notes: usize = part.measures.iter().map(|m| m.notes.len()).sum();
    assert!(
        total_notes > 0,
        "Score should have notes, got {}",
        total_notes
    );

    // Verify grand staff structure (2 staves)
    assert_eq!(first_attrs.staves, Some(2), "Piano should have 2 staves");
    assert!(first_attrs.clefs.len() >= 2, "Should have clefs for both staves");

    let treble = first_attrs.clefs.iter().find(|c| c.number == 1).expect("Should have staff 1 clef");
    assert_eq!(treble.sign, "G", "Staff 1 should be treble clef");

    let bass = first_attrs.clefs.iter().find(|c| c.number == 2).expect("Should have staff 2 clef");
    assert_eq!(bass.sign, "F", "Staff 2 should be bass clef");

    // Verify notes have staff assignments
    let staff1_notes = part.measures.iter()
        .flat_map(|m| m.notes.iter())
        .filter(|n| n.staff == Some(1))
        .count();
    let staff2_notes = part.measures.iter()
        .flat_map(|m| m.notes.iter())
        .filter(|n| n.staff == Some(2))
        .count();
    assert!(staff1_notes > 0, "Should have notes on staff 1 (treble)");
    assert!(staff2_notes > 0, "Should have notes on staff 2 (bass)");

    // Verify key signature (Db major = -5 flats)
    let key = first_attrs.key.as_ref().expect("Should have key");
    assert_eq!(key.fifths, -5, "Should be Db major (5 flats)");

    println!("✓ chopin-trois-valses.mxl parsed successfully");
    println!("  Title: {:?}", score.title);
    println!("  Composer: {:?}", score.composer);
    println!("  Version: {:?}", score.version);
    println!("  Parts: {}", score.parts.len());
    println!("  Part name: {}", part.name);
    println!("  Staves: {:?}", first_attrs.staves);
    println!("  Clefs: {} (treble={}, bass={})", first_attrs.clefs.len(), treble.sign, bass.sign);
    println!("  Key: {} fifths", key.fifths);
    println!("  Measures: {}", part.measures.len());
    println!("  Total notes: {} (staff1={}, staff2={})", total_notes, staff1_notes, staff2_notes);
}

// ─── Auto-detection ─────────────────────────────────────────────────

#[test]
fn auto_detect_format() {
    // Test that parse_bytes auto-detects format without extension hint
    let musicxml_path = sheetmusic_dir().join("auld-lang-syne.musicxml");
    let data = std::fs::read(&musicxml_path).unwrap();
    let score = scorelib::parse_bytes(&data, None).expect("Should auto-detect musicxml");
    assert_eq!(score.title.as_deref(), Some("Auld Lang Syne"));

    let mxl_path = sheetmusic_dir().join("茉莉花.mxl");
    let data = std::fs::read(&mxl_path).unwrap();
    let score = scorelib::parse_bytes(&data, None).expect("Should auto-detect mxl");
    assert_eq!(score.title.as_deref(), Some("茉莉花"));
}

// ─── Greensleeves & Amazing Grace (English lyrics) ──────────────────

#[test]
fn parse_greensleeves_musicxml() {
    let path = sheetmusic_dir().join("greensleeves.musicxml");
    let score = parse_file(&path).expect("Failed to parse greensleeves.musicxml");
    assert_eq!(score.title.as_deref(), Some("Greensleeves"));
    assert_eq!(score.parts.len(), 1);
    assert!(!score.parts[0].measures.is_empty());
}

#[test]
fn parse_amazing_grace_with_english_lyrics() {
    let path = sheetmusic_dir().join("amazing-grace.mxl");
    let score = parse_file(&path).expect("Failed to parse amazing-grace.mxl");
    assert_eq!(score.title.as_deref(), Some("Amazing Grace"));
    let lyric_count: usize = score.parts[0]
        .measures
        .iter()
        .flat_map(|m| m.notes.iter())
        .map(|n| n.lyrics.len())
        .sum();
    assert_eq!(lyric_count, 28, "Amazing Grace should have 28 English lyric syllables");
}

// ─── JSON serialization ─────────────────────────────────────────────

#[test]
fn score_to_json_roundtrip() {
    let path = sheetmusic_dir().join("auld-lang-syne.musicxml");
    let score = parse_file(&path).unwrap();
    let json = scorelib::score_to_json(&score).expect("Should serialize to JSON");

    // Verify it's valid JSON by deserializing
    let deserialized: Score =
        serde_json::from_str(&json).expect("Should deserialize from JSON");
    assert_eq!(deserialized.title, score.title);
    assert_eq!(deserialized.composer, score.composer);
    assert_eq!(deserialized.parts.len(), score.parts.len());
}
