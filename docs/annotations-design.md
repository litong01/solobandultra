# Score Annotations (Freehand Ink & Text Notes) — Design Document

> **Status:** Design only (planned for a future milestone; not yet implemented).

## 1. Overview

Musicians routinely mark up sheet music during practice — circling a tricky accidental, underlining a dynamic change, adding fingering, or jotting a short reminder ("breathe here", "watch tempo") so it is still there the next time they open the piece.

This document defines the architecture, anchoring model, data schema, UX lifecycle, and validation plan for **Score Annotations** in SoloBandUltra across iOS, Android, and the shared Rust `scorelib` engine.

### Goals
- **Whiteboard-like freehand drawing** anywhere on a rendered score using finger or stylus.
- **Short text notes** placed anywhere on the score.
- **Layout-resilient positioning**: marks stay attached to their musical location when the score reflows due to screen size / rotation, notation mode (Staff ↔ Jianpu), staff filtering, or transposition.
- **Session-based grouping**: marks created between turning Annotate Mode on and off form one manageable session that can be toggled visible/hidden, renamed, or deleted.
- **Local persistence per piece**: annotations reload automatically whenever the same piece is opened again.

### Non-Goals (v1)
- Annotating the `.mbk` PDF Book view (`PdfViewerView` / `PdfViewerScreen`) — PDF uses fixed page coordinates and is a separate feature.
- Cloud sync across devices or shared annotations in Choir mode (the schema uses UUIDs and timestamps so cloud sync can be layered on later without migration pain).
- Exporting annotations back into MusicXML or printing annotated PDFs.

---

## 2. Product Decisions

| Topic | Decision | Notes |
|---|---|---|
| **Session boundary** | One session = one **Annotate On → Annotate Off** period | Empty sessions (no strokes or text notes added) are discarded on exit. |
| **Playback behavior** | **Pause** playback when entering Annotate Mode | Remains paused when exiting Annotate Mode; user resumes manually. |
| **Annotation types** | **Freehand ink + text notes** together in v1 | Both share the same session container, anchor model, and persistence format. |
| **Input devices** | **Finger and stylus** both accepted | Apple Pencil / Android stylus get pressure/palm rejection where supported; finger always works. |
| **Persistence scope** | **Local device storage** per piece | Stored as JSON files in app-private storage (not `UserDefaults` / `SharedPreferences`). |

---

## 3. Architecture Overview

The app currently renders MusicXML to SVG in Rust (`rust/scorelib`) and displays it in a WebView (`WKWebView` on iOS, `android.webkit.WebView` on Android) with a JavaScript playback cursor driven by `PlaybackMap`. Performance feedback already injects SVG elements into the score (`rust/scorelib/src/feedback_overlay.rs`).

Score Annotations extend this pipeline with three clean layers:

```
┌─────────────────────────────────────────────────────────────────────────┐
│ Native App (iOS SwiftUI / Android Compose)                              │
│  • Annotate Mode state & toolbar (Pen, Highlighter, Text, Eraser, Undo) │
│  • Native live ink capture overlay (PKCanvasView / Compose or Ink API)  │
│  • Session manager UI (show/hide, rename, delete)                       │
│  • Local JSON persistence per piece                                     │
└───────────────────────────────┬───────────────────────────────┬─────────┘
                                │ FFI / JNI                     │ evaluateJavaScript
                                ▼                               ▼
┌───────────────────────────────────────────┐   ┌─────────────────────────┐
│ Rust scorelib                             │   │ WebView (Score SVG)     │
│  • PlaybackMap (+ per-staff Y geometry)   │   │  • <svg> score          │
│  • SVG point → musical anchor conversion  │   │  • <g id="annotation-   │
│  • Musical anchor → SVG projection        │   │      overlay"> swapped  │
│  • Stroke simplification (RDP)            │   │    in-place via JS      │
└───────────────────────────────────────────┘   └─────────────────────────┘
```

### Key Architectural Principle: Never Reload the WebView on Edits
Both `SheetMusicView.swift` (`SVGWebView.updateUIView`) and `SheetMusicScreen.kt` (`SvgWebView`) reload the entire HTML document whenever the base SVG hash changes. Reloading on every stroke would cause flicker, lose scroll/zoom state, and reset the playback cursor.

Instead:
1. The base score SVG remains unchanged.
2. Committed annotations are rendered into a dedicated `<g id="annotation-overlay">` element inside the `<svg>` via `evaluateJavaScript` (replacing only that group's inner markup).
3. On initial score load (or layout change like rotation / Jianpu / staff filter), Rust projects all visible sessions against the new `PlaybackMap` and injects or updates `<g id="annotation-overlay">` once.

### Prerequisite Cleanup (Recommended)
The score WebView HTML/JS template is currently duplicated in `SheetMusicView.swift` (`buildHTML`) and `SheetMusicScreen.kt` (`buildHtml`). Before implementing annotation JS bridges, extract the shared WebView script into a single bundled JS file loaded by both platforms so coordinate conversion and overlay updates do not drift.

---

## 4. Dynamic Anchoring Model

Because scores are rendered dynamically rather than as static images, storing raw screen pixels or raw SVG `(x, y)` coordinates breaks whenever any of the following change:
- Device width or screen rotation (`page_width`)
- Notation style (`use_jianpu`: Staff vs. Jianpu)
- Staff filter (`staff_indices_1based`, e.g., All Staves → Bass Staff only)
- Transposition (`transpose`, which can omit the Jianpu `1 = X` key label and shift horizontal spacing)

### 4.1 Extending `PlaybackMap` with Per-Staff Geometry

Today, `PlaybackMap` (`rust/scorelib/src/playback.rs`) exposes:
- `MeasurePosition`: `measure_idx` (original 0-based index in `Part.measures`), `x`, `width`, `system_idx`, and `note_positions: Vec<(time_fraction, svg_x)>`.
- `SystemPosition`: `y`, `height`, `dots_base_y`.

**Gap found in current `SystemPosition`:** It records only the overall system bounds, not each visible staff's vertical position. If a user annotates Staff 2 (bass clef) while viewing All Staves and later switches the staff filter to Staff 2 only, Staff 2 shifts upward to `system.y`. Without per-staff Y data, marks anchored only to `system.y` would float below the staff.

**Required extension:** `PartStaffInfo` in `rust/scorelib/src/renderer/layout.rs` already computes `y_offset`, `staff_nums`, and `staff_y_offsets` for every system. Extend `SystemPosition` with:

```rust
#[derive(Debug, Clone, Serialize)]
pub struct StaffPosition {
    /// 1-based global staff index (matches `staff_indices_1based` in settings).
    pub staff_idx: usize,
    /// Top Y coordinate of this staff in SVG user units.
    pub y: f64,
    /// Visual height of this staff in SVG user units (40.0 in staff mode; digit/stack height in Jianpu).
    pub height: f64,
}
```

Adding `pub staves: Vec<StaffPosition>` to `SystemPosition` is additive and backwards-compatible with existing cursor JavaScript.

### 4.2 Anchor Representation

Every annotation anchor locates a point musically:

```json
{
  "measureIdx": 12,
  "beatFrac": 0.5,
  "staffIdx": 2,
  "dyStaffUnits": -0.35
}
```

| Field | Meaning |
|---|---|
| `measureIdx` | 0-based index into `Part.measures` (`MeasurePosition.measure_idx`). Stable across repeats/unrolling, Jianpu simplification, staff filtering, and transposition. |
| `beatFrac` | Position within the measure (`0.0` = beat 1 onset, `1.0` = barline). Mapped via piecewise-linear interpolation over `MeasurePosition.note_positions` rather than `(x - measure.x) / measure.width`. Values `< 0.0` or `> 1.0` extrapolate linearly so marks in margins or over clefs/key signatures still work. |
| `staffIdx` | Optional 1-based global staff index of the nearest visible staff when drawn (`null` if drawn in the title/header area). |
| `dyStaffUnits` | Vertical offset from the staff's vertical midline (`staff.y + staff.height / 2`), divided by `staff.height` (fallback: `40.0` SVG units if `staffIdx` is `null`, relative to page top). |

**Why `note_positions` instead of measure width?**
The first measure of a system includes `left_inset` for clef, key signature, and time signature (`CLEF_SPACE`, `KEY_SIG_*`, `TIME_SIG_SPACE`). When a screen widens and that measure moves to the middle of a system, `left_inset` disappears. `note_positions` tracks actual musical beat X coordinates, so anchoring through `note_positions` keeps marks aligned with the notes rather than sliding onto the clef.

**Why staff-midline normalized Y?**
A 5-line staff is `40.0` SVG units tall (`STAFF_HEIGHT`), while a Jianpu line has a different visual height. Centering on `staff.y + staff.height / 2` keeps a circle drawn around a note centered on the melody line when toggling between Staff and Jianpu, and moves cleanly when other staves are hidden or revealed.

### 4.3 Stroke Geometry: Rigid vs. Span-Anchored

A subtle but important distinction for freehand strokes:

1. **Compact marks (default: `mode: "rigid"`)** — e.g., a circle around a sharp, a checkmark, a finger number `"3"`, or handwritten `"slow"`.
   - Store **one anchor** at the stroke's bounding-box center `(measureIdx, beatFrac, staffIdx, dyStaffUnits)`.
   - Store stroke points as **local SVG-unit offsets** `[(dx, dy), ...]` from that anchor.
   - **Why:** If a measure doubles in width on a tablet, a rigid circle stays circular and handwritten text stays legible instead of stretching horizontally.

2. **Wide / spanning marks (`mode: "span"`)** — e.g., a long underline across a measure, a bracket across beats 1–4, or a crescendo arrow spanning two measures.
   - Classify automatically on stroke completion when a stroke's horizontal span exceeds a threshold (e.g., `> 45%` of its starting measure's width, or its start and end land in different measures).
   - Store **per-point anchors** (after RDP simplification, typically 4–20 control points) so the start and end track their respective beats even when measure widths change.
   - **Cross-system reflow:** If a `span` stroke's points land on different systems after a screen resize (because a line break moved between two measures), split the rendered SVG `<path>` at the system boundary rather than drawing a diagonal streak across the entire page.

Text notes always use a single anchor (same as `rigid`).

### 4.4 Edge Cases

| Scenario | Behavior |
|---|---|
| **Hidden staff** | If `staffIdx` is not in the currently visible `SystemPosition.staves`, hide the annotation while that filter is active. Never delete it; it reappears when the staff is shown again. |
| **Title / header margin** | Points above the first system (`svgY < systems[0].y - margin`) anchor with `measureIdx: null, staffIdx: null` and normalized `(x / pageWidth, y)` relative to the header. |
| **Empty / whole-rest measures** | `note_positions` still contains start and end anchors (`1.0` at `x + width`), so interpolation degrades smoothly to linear across the measure content box. |
| **Pickup (anacrusis) measures** | `measureIdx = 0` and `effective_quarters` in `playback.rs` already normalize `beatFrac` to `0.0..=1.0` of the pickup's actual duration. |
| **Repeats & voltas** | Annotations attach to visual `measure_idx` (not unrolled `timemap` index), so marks appear once on the printed measure where the user drew them. |
| **Re-exported / edited external MusicXML** | Because external files are keyed by content hash, an edited file gets a clean slate rather than silently misplaced marks. For `.mbk` or bundled updates, store `sourceMeasureCount` in the annotation file; if it mismatches the loaded score, surface a non-destructive warning banner ("Score layout changed; annotations may be shifted"). |

---

## 5. Data Model & Persistence

### 5.1 Piece Identity (`pieceKey`)

Every score source already has a well-defined identity in the app (`docs/sbf-bundle-feature.md`):

| Source | `pieceKey` format | Stability |
|---|---|---|
| Built-in bundled sheet music | `bundled:<filename>` (e.g., `bundled:amazing-grace.mxl`) | Stable across app restarts and updates |
| `.mbk` bundle piece | `mbk:<bookId>:<xmlPath>` (e.g., `mbk:mysoloband-2026:music/chopin-trois-valses.mxl`) | Stable across bundle reloads |
| External file / Paste Link | `ext:sha256:<first-16-hex-of-raw-bytes>` | Content-addressed; matches even if file is reopened from another folder or URL |

### 5.2 JSON Schema (`schemaVersion: 1`)

```json
{
  "schemaVersion": 1,
  "pieceKey": "bundled:amazing-grace.mxl",
  "sourceMeasureCount": 16,
  "updatedAt": "2026-12-21T19:45:00Z",
  "sessions": [
    {
      "id": "8f3c2a10-6b2e-4f91-9e1a-1d2b3c4d5e6f",
      "createdAt": "2026-12-21T19:40:12Z",
      "endedAt": "2026-12-21T19:42:05Z",
      "title": null,
      "visible": true,
      "items": [
        {
          "id": "a1b2c3d4-...",
          "type": "stroke",
          "tool": "pen",
          "color": "#E53935",
          "width": 2.5,
          "opacity": 1.0,
          "anchorMode": "rigid",
          "anchor": {
            "measureIdx": 3,
            "beatFrac": 0.5,
            "staffIdx": 1,
            "dyStaffUnits": -0.1
          },
          "points": [[-8.2, -4.1], [-3.0, -9.5], [6.4, -7.2], [9.1, 2.0]]
        },
        {
          "id": "e5f6g7h8-...",
          "type": "stroke",
          "tool": "highlighter",
          "color": "#FFEB3B",
          "width": 10.0,
          "opacity": 0.35,
          "anchorMode": "span",
          "anchoredPoints": [
            { "measureIdx": 4, "beatFrac": 0.0, "staffIdx": 1, "dyStaffUnits": 0.0 },
            { "measureIdx": 4, "beatFrac": 0.5, "staffIdx": 1, "dyStaffUnits": 0.02 },
            { "measureIdx": 4, "beatFrac": 1.0, "staffIdx": 1, "dyStaffUnits": 0.0 }
          ]
        },
        {
          "id": "i9j0k1l2-...",
          "type": "text",
          "text": "Breathe!",
          "color": "#D32F2F",
          "fontSize": 13.0,
          "anchor": {
            "measureIdx": 7,
            "beatFrac": 0.75,
            "staffIdx": 1,
            "dyStaffUnits": -0.85
          }
        }
      ]
    }
  ]
}
```

### 5.3 Point Simplification & Size Budget
Raw touch/stylus sampling runs at 60–240 Hz. Before persisting a stroke, run **Ramer-Douglas-Peucker (RDP)** simplification in SVG coordinate space (`epsilon ≈ 0.8` SVG units) and round coordinates to 1–2 decimal places. A typical circle reduces from ~90 raw samples to ~12–18 points (~250 bytes of JSON), keeping even heavily annotated pieces well under 50 KB.

### 5.4 Storage Location & Durability
Do **not** store annotation JSON in `UserDefaults` or `SharedPreferences` (both load into memory eagerly and are poorly suited to variable-sized document data).
- **iOS:** `Application Support/annotations/<sha256(pieceKey)>.json` (excluded from temporary cache purging; included in standard iCloud device backup).
- **Android:** `context.filesDir/annotations/<sha256(pieceKey)>.json`.
- **Write strategy:** Atomic write (`write temp file → rename`) on every stroke/text commit and on exiting Annotate Mode.
- **Lifecycle safety:** If the app enters the background (`scenePhase == .background` on iOS, `ON_STOP` on Android) while Annotate Mode is active, flush the current session to disk and cleanly close the session so no work is lost and the user doesn't return to a half-open mode.

---

## 6. Interaction & Mode Lifecycle

### 6.1 Modes

1. **View Mode (Default)**
   - Identical to today's app: vertical scroll, pinch-zoom, tap-to-seek, playback cursor.
   - All `visible: true` annotation sessions render passively in `<g id="annotation-overlay">` with `pointer-events: none`.

2. **Annotate Mode**
   - Toggled from a dedicated **Annotate** button (pen icon) in the top bar or playback bar.
   - **On Enter:**
     - Create a new in-memory `AnnotationSession` (assigned a UUID and `createdAt`).
     - If `playbackManager.isPlaying`, call `playbackManager.pause()`.
     - Disable WebView click-to-seek and single-finger scrolling.
     - Show a subtle border/banner indicator ("Annotating") and the floating tool strip.
   - **While Active:**
     - **One finger or stylus** draws (Pen / Highlighter), erases (Eraser), or places/edits a text note (Text).
     - **Two fingers** pan and pinch-zoom the score so the player can navigate to another system without exiting Annotate Mode and splitting their session.
     - **Undo / Redo** operates on items within the current session.
     - **Eraser** uses whole-item hit-testing (tapping or swiping across any visible stroke or text note removes that item — including items from earlier visible sessions, recorded on the undo stack). Vector whole-stroke erasing is much cleaner and faster than bitmap pixel erasing.
     - **Text tool:** Tap anywhere on the score to open an inline/popover text input anchored at the tapped point. Tap an existing text note in Text mode to edit or move it.
   - **On Exit ("Done"):**
     - If `activeSession.items` is non-empty, set `endedAt`, append to `PieceAnnotations.sessions`, and persist atomically.
     - If empty, discard without creating an empty session entry.
     - Restore WebView single-finger scroll and tap-to-seek.
     - Keep playback paused.

### 6.2 Choir Mode Interaction
When the user is joined to a Choir room (`choirManager.isJoined`), playback controls are synchronized across all participants. Entering Annotate Mode while in a choir should either:
- **Option A (Recommended for v1):** Disable the Annotate button while joined to a choir with a short tooltip ("Leave choir to annotate"), avoiding confusing desynchronized local pauses.
- **Option B:** Allow local annotation only when choir playback is stopped, auto-exiting Annotate Mode if a remote `play` command arrives.

### 6.3 Session Management UI
A lightweight **Sessions** button inside the Annotate toolbar (and accessible from the top-right `⋮` menu when the piece has saved annotations) opens a sheet listing sessions newest-first:
- Default label: formatted date/time (e.g., `Dec 21, 7:40 PM`) + item count badge (e.g., `5 marks`), optionally editable to a custom title (e.g., `"Lesson with Ms. Chen"`).
- **Eye toggle** to show/hide a session without deleting it (plus a quick "Hide All / Show All" toggle).
- **Delete** individual session (with confirmation) or **Clear All** for the piece.

---

## 7. Platform Implementation Notes

### 7.1 Rust (`rust/scorelib`)
Add a new module `rust/scorelib/src/annotations.rs` (analogous to `feedback_overlay.rs`) exposing pure, deterministic functions:
- `svg_stroke_to_anchored(raw_points_json, playback_map_json, style_json) -> Result<String, String>`
  - Simplifies raw SVG-space points with RDP, classifies `rigid` vs. `span`, computes musical anchor(s), returns serialized `AnnotationItem`.
- `project_annotations_to_svg_group(annotations_json, playback_map_json) -> Result<String, String>`
  - Filters `visible` sessions and items whose `staffIdx` is present in the current layout.
  - Projects `rigid` strokes (smooth quadratic Bézier SVG `<path>`), `span` strokes (splitting across system breaks if needed), and `text` items (`<text>` with optional subtle white halo `paint-order="stroke"` for readability over staff lines).
  - Returns `<g id="annotation-overlay" pointer-events="none">...</g>`.

Expose both via C FFI (`lib.rs` → `ScoreLibBridge.swift`) and JNI (`android.rs` → `ScoreLib.kt`, wrapped in `catch_unwind`). Putting geometry and SVG serialization in Rust guarantees pixel-identical rendering between iOS and Android and makes anchor math unit-testable with `cargo test`.

### 7.2 iOS
- **Capture:** Overlay a transparent `PKCanvasView` (PencilKit) over `WKWebView` only while Annotate Mode is active, with `drawingPolicy = .anyInput` so both finger and Apple Pencil draw.
- **Coordinate mapping:** Read the WebView's current `scrollView.contentOffset`, `scrollView.zoomScale`, and SVG scale factor (`getScaleFactor()`) to convert finished `PKStroke` control points into SVG user units before passing them to Rust.
- **Live vs. committed rendering:** `PKCanvasView` provides zero-latency native ink while the finger/Pencil is down. On `canvasViewDrawingDidChange` (stroke completion), convert the stroke → anchor via Rust → update `<g id="annotation-overlay">` via `evaluateJavaScript` → clear `PKCanvasView.drawing`. This gives native PencilKit feel during drawing while keeping committed marks vector-sharp in SVG across zoom levels.
- **Two-finger scroll/zoom:** Configure `PKCanvasView` / gesture recognizers so 2-finger pan and pinch pass through to `webView.scrollView`.

### 7.3 Android
- **Capture:** Overlay a transparent drawing surface over `SvgWebView` in `SheetMusicScreen.kt` while Annotate Mode is active.
  - **Preferred:** Jetpack Ink (`androidx.ink`, `InProgressStrokesView`) for low-latency stylus + finger capture.
  - **Fallback:** Compose `Canvas` with `pointerInput` tracking single-pointer drags (passing multi-pointer gestures through to `WebView` for 2-finger scroll/zoom).
- **Commit pipeline:** Identical to iOS — convert completed stroke points using the WebView scroll/scale transform into SVG units → call `ScoreLib.svgStrokeToAnchored` → update `<g id="annotation-overlay">` via `webView.evaluateJavascript`.

### 7.4 Tool Palette (v1)
Keep the palette compact so it never crowds the score:
- **Tools:** Pen, Highlighter, Text, Eraser
- **Colors (5 presets):** Red (`#E53935`, default), Blue (`#1E88E5`), Green (`#43A047`), Black (`#212121`), Yellow (`#FDD835`, highlighter default)
- **Widths (3 presets):** Thin, Medium (default), Thick
- **Actions:** Undo, Redo, Sessions list, Done

---

## 8. Validation Plan (Before Full Build)

Because dynamic anchoring and touch ergonomics carry the highest risk, validate in four stages before building the full UI:

### Phase 0 — Rust Anchor Matrix Tests (No UI)
Add unit tests in `rust/scorelib/tests/annotations_tests.rs` against bundled scores (`amazing-grace.mxl`, `chopin-trois-valses.mxl`, `brahms-lullaby.musicxml`, `主在圣殿中.mxl`):
1. **Width reflow:** Anchor marks at `page_width = 820.0`, re-project at `375.0` (phone) and `1200.0` (tablet). Assert each projected mark stays within its target measure's `[x, x + width]` and target staff's vertical band.
2. **Staff ↔ Jianpu:** Anchor in Staff mode, project in Jianpu mode (and vice versa). Verify rigid circles stay centered on their target beat and staff midline.
3. **Staff filter:** Anchor on Staff 1 and Staff 2 in All Staves mode; filter to Staff 2 only. Verify Staff 1 marks are hidden and Staff 2 marks align with Staff 2's new `y`.
4. **Transposition:** Anchor at `transpose = 0`, project at `transpose = +3` in Jianpu (where `1 = X` disappears). Verify X tracks the beat rather than shifting left.
5. **Cross-system span stroke:** Anchor a stroke spanning measures 3–4 when they share a system; narrow `page_width` until a line break falls between measures 3 and 4; verify two cleanly split SVG paths with no cross-page diagonal line.
6. **Pickups & repeats:** Verify `measure_idx` stability on scores with pickups and repeat barlines.

### Phase 1 — iOS Input & Alignment Spike
Build a minimal internal prototype on iOS to verify:
- Zero visual jump between the live `PKCanvasView` stroke and the committed SVG path after lift.
- Reliable 1-finger/Pencil drawing vs. 2-finger scrolling and pinch-zooming.
- No WebView reload, flicker, or playback cursor reset when committing strokes.

### Phase 2 — Performance Benchmark
Project 300 strokes + 30 text notes onto `chopin-trois-valses.mxl` across a layout change:
- Target: `< 16 ms` for Rust projection + WebView `<g>` DOM swap on mid-range mobile devices.

### Phase 3 — Android Parity & Persistence Hardening
- Verify Android touch capture and 2-finger passthrough.
- Cross-platform round-trip test: take an annotation JSON saved on iOS, load it on Android, and confirm identical projected SVG.
- Kill-switch / backgrounding test: force-background mid-session and confirm strokes are persisted without corrupting the JSON file.

---

## 9. Future Extensions (Post-v1)

- **Cloud Sync:** Because `PieceAnnotations` is keyed by `pieceKey` and every session/item carries a UUID and ISO-8601 timestamp, syncing per-session records to a user's account can be added via append/merge without changing the anchor format.
- **Choir / Teacher Layers:** Read-only shared sessions (e.g., a choir director's markings) can render as an additional `AnnotationSession` with a `source: "choir"` badge and its own visibility toggle.
- **PDF Book Annotations:** A separate page-normalized coordinate schema (`page`, `nx`, `ny` in `0.0..=1.0`) for `PdfViewerView` / `PdfViewerScreen`, reusing the same toolbar and session UI.
