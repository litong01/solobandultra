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
    assert!(svg.contains("1 = "), "Key label should appear");
    assert!(svg.matches("<ellipse").count() <= 2, "Jianpu should not draw staff noteheads");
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
