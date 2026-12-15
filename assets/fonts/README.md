# Bundled fonts

Place `.ttf`, `.otf`, and `.ttc` files here. They are copied to Android and iOS by `./build-rust.sh` (see `deploy_fonts`).

## Fonts (scores, jianpu digits, lyrics, body text)

- **Edwin-Bold.otf**, **Edwin-Italic.otf** — Edwin (OFL serif font for jianpu digits, Western lyrics, and body/titles; jianpu marks such as octave dots, underlines, dashes, and accidentals are drawn as SVG shapes in `scorelib`)
- **NotoSansCJK-Regular.ttc** — Noto Sans CJK (Chinese, Japanese, Korean). Primary CJK font for lyrics. TTC contains SC/TC/JP/KR faces.

After adding any `.ttf`, `.otf`, or `.ttc`, run `./build-rust.sh` (or your full app build) so they are deployed to the app. Release builds on GitHub Actions also copy these fonts into the iOS and Android bundles.
