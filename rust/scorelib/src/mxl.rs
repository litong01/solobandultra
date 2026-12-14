//! MXL file handler — reads compressed MusicXML (.mxl) archives.
//!
//! An .mxl file is a ZIP archive containing:
//!   - META-INF/container.xml  — declares the root MusicXML file path
//!   - <rootfile>.xml          — the actual MusicXML content (e.g., score.xml)
//!   - (optional) other files  — images, sounds, etc.

use std::io::{Cursor, Read};
use zip::ZipArchive;

use crate::model::Score;
use crate::parser;

/// Read and parse a .mxl file from raw bytes.
pub fn parse_mxl(data: &[u8]) -> Result<Score, String> {
    let xml = extract_musicxml_from_mxl(data)?;
    parser::parse_musicxml(&xml)
}

/// Extract the MusicXML content string from .mxl bytes.
pub fn extract_musicxml_from_mxl(data: &[u8]) -> Result<String, String> {
    let cursor = Cursor::new(data);
    let mut archive =
        ZipArchive::new(cursor).map_err(|e| format!("Failed to open MXL archive: {e}"))?;

    // Step 1: Read container.xml to find the root MusicXML file
    let root_file_path = read_container_xml(&mut archive)?;

    // Step 2: Read the root MusicXML file
    let root_file = archive
        .by_name(&root_file_path)
        .map_err(|e| format!("Root file '{root_file_path}' not found in archive: {e}"))?;

    // Guard against zip bombs: reject files claiming >100 MB uncompressed.
    const MAX_UNCOMPRESSED_SIZE: u64 = 100 * 1024 * 1024;
    if root_file.size() > MAX_UNCOMPRESSED_SIZE {
        return Err(format!(
            "MXL root file too large ({} bytes, max {})",
            root_file.size(),
            MAX_UNCOMPRESSED_SIZE
        ));
    }

    // Also cap actual bytes read as a secondary defence (ZIP header size
    // can be spoofed), using a Read adapter with a limit.
    let mut limited = root_file.take(MAX_UNCOMPRESSED_SIZE + 1);
    let mut xml = String::new();
    limited
        .read_to_string(&mut xml)
        .map_err(|e| format!("Failed to read '{root_file_path}': {e}"))?;
    if xml.len() as u64 > MAX_UNCOMPRESSED_SIZE {
        return Err("MXL root file exceeds maximum allowed size".to_string());
    }

    Ok(xml)
}

/// Parse META-INF/container.xml to find the root MusicXML file path.
fn read_container_xml(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Result<String, String> {
    // First, try to read container.xml
    let container_xml = {
        match archive.by_name("META-INF/container.xml") {
            Ok(container_file) => {
                // container.xml should be tiny; cap at 1 MB as a safety measure.
                let mut limited = container_file.take(1_024 * 1_024);
                let mut xml = String::new();
                limited
                    .read_to_string(&mut xml)
                    .map_err(|e| format!("Failed to read container.xml: {e}"))?;
                Some(xml)
            }
            Err(_) => None,
        }
    }; // mutable borrow of archive is released here

    // If we got container.xml, parse it for the rootfile path
    if let Some(xml) = container_xml {
        let doc = roxmltree::Document::parse(&xml)
            .map_err(|e| format!("Failed to parse container.xml: {e}"))?;

        for node in doc.descendants() {
            if node.tag_name().name() == "rootfile" {
                if let Some(path) = node.attribute("full-path") {
                    return Ok(path.to_string());
                }
            }
        }

        return Err("No rootfile found in container.xml".to_string());
    }

    // Fallback: look for common MusicXML filenames in the archive
    let names: Vec<String> = (0..archive.len())
        .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();

    // Look for .xml or .musicxml files (not in META-INF)
    for name in &names {
        if !name.starts_with("META-INF/")
            && (name.ends_with(".xml") || name.ends_with(".musicxml"))
        {
            return Ok(name.clone());
        }
    }

    Err(format!(
        "No MusicXML file found in archive. Files: {:?}",
        names
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn extract_mxl_invalid_data_returns_err() {
        let result = extract_musicxml_from_mxl(b"not a zip file");
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.to_lowercase().contains("archive") || err.to_lowercase().contains("zip"));
    }

    #[test]
    fn extract_mxl_valid_archive_returns_xml() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sheetmusic/茉莉花.mxl");
        if !path.exists() {
            eprintln!("Skipping extract_mxl_valid_archive_returns_xml: {:?} not found", path);
            return;
        }
        let data = std::fs::read(&path).unwrap();
        let xml = extract_musicxml_from_mxl(&data).unwrap();
        assert!(xml.contains("score-partwise") || xml.contains("score-timewise"));
    }

    #[test]
    fn parse_mxl_valid_returns_score() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../sheetmusic/茉莉花.mxl");
        if !path.exists() {
            eprintln!("Skipping parse_mxl_valid_returns_score: {:?} not found", path);
            return;
        }
        let data = std::fs::read(&path).unwrap();
        let score = parse_mxl(&data).unwrap();
        assert!(!score.parts.is_empty());
        assert!(score.measure_count() > 0);
    }
}
