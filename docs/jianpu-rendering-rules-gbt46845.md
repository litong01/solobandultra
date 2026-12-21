# Jianpu Rendering Specification (GB/T 46845—2025)

Extracted from `docs/GBT+46845-2025.pdf` (*音乐曲谱出版 简谱 通用规范 / Music score publishing — Numbered musical notation — General specifications*, published 2025-12-02, effective 2026-04-01).

This document defines the normative rendering rules for `rust/scorelib/src/renderer/` when `use_jianpu == true`, along with an audit of current codebase gaps.

---

## 1. Staff Structure, Barlines & System Connectors (§5.2–§5.5, §5.8)

| Clause | Rule |
|---|---|
| **§5.2.4(a)** | Measure width adapts to the quantity of symbols in the measure. |
| **§5.2.4(b)** | Barline height matches the note/rest font size (not a tall 5-line staff). |
| **§5.2.4(c), §5.5.3, §5.8.2.2(f)** | Barlines, double barlines (`段落线`), final barlines (`终止线`), and repeat barlines (`段落反复号`) are drawn **per single-line staff individually** — even in grand staves (`大谱表`) and bracketed systems (`直连谱表`), they do **not** span across staves. |
| **§5.2.4(d)** | Omit the left barline of the first measure on every system line. |
| **§5.3.2** | Grouped staves have a thin vertical connecting line (`连谱线`, barline width) at the left edge. **App deviation:** drawn on every jianpu system, including a single part with a single stave. |
| **§5.3.3** | Grand staff (`大谱表`, single player / keyboard / guzheng, etc.) places a **curly brace (`花连谱号`)** to the left of the connecting line. **App deviation:** omitted in jianpu in favor of the uniform winged bracket (`[`) across all systems (1, 2, or more staves) so the left edge looks consistent and never overlaps a brace with a bracket. |
| **§5.3.4** | Multi-performer ensemble/choir (`直连谱表`) places a **thick vertical bracket with angled hooks (`直连谱号`)** to the left of the connecting line. **App deviation:** the same winged bracket is drawn on every jianpu system (single or multiple staves/parts) so each line's notes are clearly grouped at the left edge, since grouping was hard to read in squeezed layouts. |
| **§5.8.2.2(a)** | A forward repeat at the start of a staff with a time signature sits **to the right of the time signature**. |
| **§5.8.2.2(b)** | Omit an opening forward repeat at the very start of the piece. |
| **§5.8.2.2(c)** | Adjacent end-repeat + start-repeat merge into one shared heavy line (`:‖:`). |
| **§5.8.2.2(d)** | Never place a forward repeat at the end of a system line; move it to the start of the next line and place a regular barline at the end of the previous line. |
| **§5.8.2.3** | Volta brackets (`跳房子`): italic Arabic numerals with trailing dot (`1.`, `2.`) inside top-left of bracket (uppercase Roman `Ⅰ.`, `Ⅱ.` for repeated same-verse vocal lyrics). Left/right hooks align with start/end barlines or notes. Open-ended bracket when spanning >1 line. |
| **§5.9.2–§5.9.5** | Measure numbers: Arabic numerals (optionally boxed) every 5/10 bars or at the first bar of each system; pickup measures (`不完全小节`) are not counted as bar 1. |

---

## 2. Key Signature & Time Signature (§6.2.9, §6.3.11)

| Clause | Rule |
|---|---|
| **§6.2.9.1** | Key signature is written `1 = X` with an **uppercase Latin letter** (e.g., `1 = C`, `1 = G`, `1 = ♭B`). |
| **§6.2.9.2(a)** | Opening key signature sits **above the first staff at the left**, with `"1"` vertically aligned with the first note of the staff. |
| **§6.2.9.2(b)** | Mid-score key change sits **above the staff** with `"1"` vertically aligned with the first note of the new key. |
| **§6.3.11.4(a)** | **Vocal scores:** opening time signature sits **to the right of the opening key signature** (above the staff, separated by ~1 character space). |
| **§6.3.11.5(a), §6.3.11.6** | **Instrumental & mixed vocal+instrumental scores:** opening time signature sits at the **left end of the first staff line** (right of `连谱线`), on every single-line staff in multi-staff systems. |
| **§6.3.11.5(b), §6.3.11.7(a)** | Mid-score time signature change sits at the start of the new measure. |
| **§6.3.11.7(b)** | When a time signature change occurs at the start of a new system line, draw a **cautionary time signature** after a slightly shifted final barline at the end of the previous line. |

---

## 3. Pitch, Octave Dots & Accidentals (§6.2.4, §6.2.5, §6.2.7)

| Clause | Rule |
|---|---|
| **§6.2.2–§6.2.3** | Scale degrees `1`–`7` = movable-do (`do re mi fa sol la si`); `0` = rest; `X` = unpitched/percussion (§6.3.6). |
| **§6.2.4.1–§6.2.4.2** | High octave dots sit centered directly above the digit; low octave dots sit centered directly below. Multiple octaves stack vertically. |
| **§6.2.4.3, §6.3.5.4** | When both underlines (`减时线`) and low octave dots are present, **low octave dots MUST sit BELOW all underlines**. |
| **§6.2.7** | Middle-octave `do` (`中音 1`) registration depends on the key (e.g., C4 for C/D/E/F, G3/A3/B3 for G/A/B keys) so octave boundaries follow the key's `1` rather than a fixed C4 cutoff, avoiding excessive octave dots. |
| **§6.2.5.2** | Five accidental glyphs: sharp (`♯`), flat (`♭`), double-sharp (`𝄪`), double-flat (`𝄫`), natural (`♮`). |
| **§6.2.5.3(a)–(c)** | Accidentals sit tightly to the **upper-left** of the digit, closest to the digit. Left-to-right order of left-side symbols: fingering → arpeggio → grace note → accidental → digit. |
| **§6.2.5.4(a)–(f)** | Measure-scoped accidentals: applies to subsequent **same-octave** notes in the same measure; does **not** apply to other octaves; carries across barline ties (re-notated as reminder after a line break); re-notated if the pitch recurs after a tied note ends; marked independently per voice in single-staff polyphony. |
| **§6.2.5.5** | Switching directly from `♯` to `♭` (or `𝄪` to `♯`) does not require a preceding `♮`; cancelling `𝄪`/`𝄫` uses a single `♮`. |

---

## 4. Duration: Dashes, Underlines, Rests, Dots & Beat Grouping (§6.3.4–§6.3.8, §6.3.13)

| Clause | Rule |
|---|---|
| **§6.3.5.1–§6.3.5.2** | **Dashes (`增时线`)**: placed to the right of a pitched note (`1`–`7`). Each dash adds 1 quarter note (`half = 1 dash`, `dotted half = 2 dashes`, `whole = 3 dashes`, `dotted whole = 5 dashes`). Each dash occupies the spacing of a basic note. |
| **§6.3.5.3–§6.3.5.4** | **Underlines (`减时线`)**: placed below the digit (`1 = eighth`, `2 = 16th`, `3 = 32nd`). Additional lines stack downward. |
| **§6.3.7.2** | **Rests (`普通休止符`) NEVER use dashes (`-`)!** Longer rests repeat quarter rests `0`: half rest = `0 0`, whole rest = `0 0 0 0`. |
| **§6.3.8.5, §6.3.8.6(d)–(e)** | Quarter and shorter rests may use dots (`0.`, underlined `0.`); rests longer than a quarter repeat `0` instead of dots (`dotted half rest = 0 0 0`, `dotted whole rest = 0 0 0 0 0 0`). |
| **§6.3.8.3, §6.3.8.6(a)–(b)** | Dotted half notes use 2 dashes (`X - -`), dotted whole notes use 5 dashes (`X - - - - -`), never a dot. Quarter and shorter notes use dot(s) tightly to the right without touching the digit; double/triple dots align horizontally. |
| **§6.3.13.3, §5.11.2.3(b)** | **Beat grouping (`时值组合法`)**: Underlines MUST be grouped **by beat (`以“拍”为单位`)** and **MUST NOT connect continuously across beat boundaries**. |
| **§6.3.13.4** | Simple meters (`2/4`, `3/4`, `4/4`): break underlines at every quarter-note beat boundary. Exception: in `2/4`, continuous eighth notes across the measure may share one underline. Rests within a beat group with adjacent notes. |
| **§6.3.13.5** | Compound meters (`6/8`, `9/8`, `12/8`): group underlines by compound beat (3 eighths = 1 dotted-quarter beat); break between compound beats. |
| **§6.3.13.6** | Mixed meters (`5/4`, `5/8`, `7/8`): break underlines according to the metric grouping (`2+3`, `3+2`, `2+2+3`, etc.). |
| **§6.3.7.3** | Multi-measure rest (`小节休止符`, ≥2 full bars): centered `|-- N --|` symbol; must split at tempo changes, rehearsal marks, or time-signature changes (§6.3.7.4). |

---

## 5. Layout, Alignment & Multi-Voice Single Staff (§5.10–§5.11)

| Clause | Rule |
|---|---|
| **§5.11.2.3(a)** | Horizontal spacing is proportional to note duration (`按时值占位`). |
| **§5.11.2.3(c)** | A single note or chord filling an entire measure sits at **beat 1** (left), never centered in the measure. |
| **§5.11.2.3(e)** | Trailing right-side symbols (post-grace notes, glissandi) sit **after** any dots or dashes. |
| **§5.11.3.2** | Vertical alignment across connected staves by beat and subdivision; reserve horizontal clearance in other staves when one staff has accidentals or grace notes so beat columns stay aligned. |
| **§5.10.2–§5.10.4** | Single-staff multi-voice notation uses either **parallel voices** (`并列声部记法`: merged centered dashes, merged bottom underlines, **unmerged dots**, merged equal rests, merged slur above top voice, **unmerged ties**) or **primary/subordinate** (`主从声部记法`: normal melody above, smaller subordinate voice below, independent underlines). Do not mix the two styles. |

---

## 6. Ties, Slurs, Tuplets, Grace Notes & Articulations (§6.3.9–§6.3.12, §7)

| Clause | Rule |
|---|---|
| **§6.3.9.2, §7.10.6** | Ties (`延音线`) and slurs (`连音线`) are always drawn **above** the notes, **above any high octave dots**. Endpoints align with the **note digit** (not dashes or dots). |
| **§6.3.9.2** | Each tie connects only two adjacent same-pitch notes; 3+ tied notes get individual ties between each pair. |
| **§7.10.2.2(a)** | When a tie and a slur overlap (**double slur / 双连线**), the **tie sits below** and the **slur arches over it**. |
| **§6.3.9.3, §7.10.2.3** | Line-break continuations: previous line ends near (not touching) the final barline preserving curve slope; next line draws an incoming continuation arc to the first note. |
| **§6.3.12.2, §6.3.12.6** | Tuplets (`连音符`): arc or bracket **above the notes (and high octave dots)** with an **italic Arabic numeral** centered in the gap/opening. |
| **§7.5.2.1–§7.5.2.2** | Grace notes (`倚音`): small **16th notes (2 underlines)** placed at the **upper-left** (leading) or **upper-right** (trailing) of the principal note, with an **elbow-curved slur line** from beneath the underlines to the principal note. |
| **§6.3.10.2** | Fermata (`延长号`) sits directly above the note; other symbols sit above it. |
| **§7.9.2.2** | Staccato (`普通断音`) in jianpu is a **downward-pointing solid triangle (`▼`)** above the note — **never a dot** (which means high octave). |
| **§7.9.5** | Articulations generally sit **below** slurs/tuplets (standalone endpoint articulations may sit above). |
| **§7.3.6.3, §7.3.8** | Dynamics and hairpins sit **below** the staff in instrumental scores, **above** the staff in vocal scores, and between staves in grand staves when shared. |
| **§7.11.7** | Bottom-to-top stacking above a note: ornaments → harmonics → accent/staccato/tenuto → fingering → bowing. |

---

## 7. Implementation Status (vs. GB/T 46845—2025)

| Priority | Area | Clause | Status | Notes |
|---|---|---|---|---|
| **P0** | Major 7th pitch mapping | §6.2.2 | **Done** | Fixed `semitone_to_degree_acc`: `11 => (7, None)` in `jianpu.rs`. |
| **P0** | Key-relative octave dots | §6.2.7 | **Done** | Anchored to `middle_do_midi_for_key(key_fifths_for_degree)` in `jianpu.rs` (preserves transpose behavior; clamped `-4..=4`). |
| **P0** | Long rests (`0 0`, `0 0 0`, `0 0 0 0`) | §6.3.7.2, §6.3.8.6 | **Done** | Rests repeat `0` at beat columns with digit-width grid clearance (`beat_map.rs`), never dashes. Fixed dotted short-note underlines (`0.75`, `0.375`) and dotted whole (`5` dashes). |
| **P0** | Underline beat grouping | §6.3.13, §5.11.2.3(b) | **Done** | `beat_group_index` breaks underline beams at beat boundaries for simple (`2/4`, `3/4`, `4/4`), compound (`6/8`, `9/8`, `12/8`), and mixed (`5/8`, `7/8`) meters. |
| **P1** | Tie / Slur / Tuplet clearance & double slurs | §6.3.9.2, §7.10.2.2(a), §7.10.6, §6.3.12.6 | **Done** | `jianpu_note_top_ys` accounts for high octave dots; slurs arch above ties (double slur); cross-system incoming continuations start at `sys_prefix_x + 4.0`; tuplets use split bracket with italic numeral above high octave dots. |
| **P1** | Grace notes (`倚音`) | §7.5.2.1 | **Done** | Upper-left small 16th notes (2 underlines) with elbow-curved slur to principal note and left column rod clearance in `beat_map.rs`. |
| **P1** | Accidentals (`♯ ♭ 𝄪 𝄫 ♮`) | §6.2.5.2–§6.2.5.5 | **Done** | Added natural (`♮`) and true double-sharp (`𝄪`) glyphs; measure-scoped per-`(voice, degree, octave)` accidental tracking with barline-tie carry-over. |
| **P2** | Barlines & connectors | §5.2.4(b)–(c), §5.3, §5.5.3, §5.8.2.2 | **Done** | Per-single-line-staff digit-height barlines (`render_barlines_jianpu`), omit piece-start forward repeat, italic volta numbers, `连谱线` + curly brace (`花连谱号`) for grand staves, winged bracket (`直连谱号`) always drawn on jianpu systems (app deviation from §5.3, see above). |
| **P2** | Key/time placement & dynamics | §6.2.9.2, §7.3.8 | **Done** | Key label `1 = X` raised cleanly above digits; vocal dynamics default above staff and instrumental dynamics default below when unspecified. App exception: `1 = X` is omitted on transposed scores (digits are relative to the concert key, so a fixed tonic label would contradict the accidentals and octave dots). |
| **Future** | Staccato (`▼`) & articulations | §7.9.2.2 | **Pending parser** | `model.rs` does not yet parse `<articulations>`; when added, jianpu staccato must use downward solid triangle `▼` (never a dot). |
