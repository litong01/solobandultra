#!/usr/bin/env bash
#
# Build a signed Release iOS archive locally and upload it to App Store Connect.
#
# Rust is compiled in Docker via ./build-rust.sh, so no Rust/Cargo install is
# needed. Archiving, signing and uploading use Xcode on the host (macOS only).
#
# Prerequisites: Xcode, and Docker Desktop running.
#
# Usage:
#   TEAM_ID=... \
#   P12_PASSWORD=... \
#   APP_STORE_CONNECT_KEY_ID=... \
#   APP_STORE_CONNECT_ISSUER_ID=... \
#   ./scripts/ios-upload.sh /path/to/creds-folder
#
# Expected files inside the credentials folder (auto-detected by extension, or
# override with CERT_FILE / PROFILE_FILE / ASC_KEY_FILE):
#   - *.p12                  Apple Distribution signing certificate
#   - *.mobileprovision      App Store provisioning profile for com.mysoloband.app
#   - AuthKey_<ID>.p8 (*.p8) App Store Connect API private key
#
# Optional environment variables:
#   CREDS_DIR     Path to credentials folder (alternative to positional arg)
#   BUNDLE_ID     Bundle identifier (default: com.mysoloband.app)
#   BUILD_NUMBER  CFBundleVersion / CURRENT_PROJECT_VERSION (default: YYYYMMDDHHMM)
#   SKIP_UPLOAD   Set to 1 to archive and export the IPA without uploading

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

CREDS_DIR="${1:-${CREDS_DIR:-}}"
BUNDLE_ID="${BUNDLE_ID:-com.mysoloband.app}"
BUILD_NUMBER="${BUILD_NUMBER:-$(date +%Y%m%d%H%M)}"
PROJECT_DIR="$REPO_ROOT/ios/SoloBandUltra"
PBX_PATH="$PROJECT_DIR/SoloBandUltra.xcodeproj/project.pbxproj"
die() {
  echo "Error: $*" >&2
  exit 1
}

if [ -z "$CREDS_DIR" ] || [ ! -d "$CREDS_DIR" ]; then
  die "Provide a valid credentials folder as the first argument or via CREDS_DIR."
fi

# Locate credential files
find_single() {
  local pattern="$1"
  local label="$2"
  local matches=()
  while IFS= read -r f; do
    matches+=("$f")
  done < <(find "$CREDS_DIR" -maxdepth 1 -type f -name "$pattern" | sort)

  if [ "${#matches[@]}" -eq 0 ]; then
    die "No $label ($pattern) found in $CREDS_DIR"
  elif [ "${#matches[@]}" -gt 1 ]; then
    die "Multiple $label files ($pattern) found in $CREDS_DIR; set the explicit *_FILE env var."
  fi
  echo "${matches[0]}"
}

CERT_FILE="${CERT_FILE:-$(find_single '*.p12' 'distribution certificate')}"
PROFILE_FILE="${PROFILE_FILE:-$(find_single '*.mobileprovision' 'provisioning profile')}"
ASC_KEY_FILE="${ASC_KEY_FILE:-$(find_single '*.p8' 'App Store Connect API key')}"

# Infer APP_STORE_CONNECT_KEY_ID from AuthKey_<ID>.p8 if not set
if [ -z "${APP_STORE_CONNECT_KEY_ID:-}" ]; then
  base="$(basename "$ASC_KEY_FILE")"
  if [[ "$base" =~ ^AuthKey_([A-Za-z0-9]+)\.p8$ ]]; then
    APP_STORE_CONNECT_KEY_ID="${BASH_REMATCH[1]}"
  fi
fi

# Validate required environment variables
missing=0
for var in TEAM_ID P12_PASSWORD APP_STORE_CONNECT_KEY_ID APP_STORE_CONNECT_ISSUER_ID; do
  if [ -z "${!var:-}" ]; then
    echo "Error: environment variable $var is not set" >&2
    missing=1
  fi
done
[ "$missing" -eq 0 ] || exit 1

# Validate required tools
for cmd in xcodebuild xcrun security plutil lipo python3 docker; do
  command -v "$cmd" >/dev/null 2>&1 || die "Required tool '$cmd' not found in PATH."
done
docker info >/dev/null 2>&1 || die "Docker is not running. Start Docker Desktop and try again."

# Temporary workspace and cleanup trap
WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/soloband-ios-upload.XXXXXX")"
KEYCHAIN_PATH="$WORK_DIR/app-signing.keychain-db"
PBX_BACKUP="$WORK_DIR/project.pbxproj.orig"
COPIED_ASC_KEY=""
ORIG_KEYCHAINS=()
while IFS= read -r kc; do
  kc="${kc//\"/}"
  kc="$(echo "$kc" | xargs)"
  [ -n "$kc" ] && ORIG_KEYCHAINS+=("$kc")
done < <(security list-keychains -d user)

cleanup() {
  if [ -f "$PBX_BACKUP" ]; then
    cp "$PBX_BACKUP" "$PBX_PATH" 2>/dev/null || true
  fi
  if [ -n "$COPIED_ASC_KEY" ] && [ -f "$COPIED_ASC_KEY" ]; then
    rm -f "$COPIED_ASC_KEY" 2>/dev/null || true
  fi
  if [ -f "$KEYCHAIN_PATH" ]; then
    security delete-keychain "$KEYCHAIN_PATH" 2>/dev/null || true
  fi
  if [ "${#ORIG_KEYCHAINS[@]}" -gt 0 ]; then
    security list-keychains -d user -s "${ORIG_KEYCHAINS[@]}" 2>/dev/null || true
  fi
  rm -rf "$WORK_DIR"
}
trap cleanup EXIT

echo "==> Using Xcode:"
xcodebuild -version

echo "==> Copying app icon..."
rm -f "$PROJECT_DIR/SoloBandUltra/Assets.xcassets/AppIcon.appiconset/app-icon-1024.png"
cp "$REPO_ROOT/icon/app-icon-1024.png" "$PROJECT_DIR/SoloBandUltra/Assets.xcassets/AppIcon.appiconset/app-icon-1024.png"
rm -f "$PROJECT_DIR/SoloBandUltra/Assets.xcassets/AppIconImage.imageset/app-icon-1024.png"
cp "$REPO_ROOT/icon/app-icon-1024.png" "$PROJECT_DIR/SoloBandUltra/Assets.xcassets/AppIconImage.imageset/app-icon-1024.png"

# Compiles Rust in Docker, creates libscorelib.xcframework and copies the fonts.
echo "==> Building Rust library in Docker..."
"$REPO_ROOT/build-rust.sh" ios

echo "==> Resolving Swift Package dependencies..."
(
  cd "$PROJECT_DIR"
  xcodebuild -resolvePackageDependencies \
    -project SoloBandUltra.xcodeproj \
    -scheme SoloBandUltra
)

echo "==> Installing signing certificate and provisioning profile..."
KEYCHAIN_PASSWORD="$(uuidgen)"
security create-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN_PATH"
security set-keychain-settings -lut 21600 "$KEYCHAIN_PATH"
security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN_PATH"
security import "$CERT_FILE" -P "$P12_PASSWORD" -A -t cert -f pkcs12 -k "$KEYCHAIN_PATH"
security set-key-partition-list -S apple-tool:,apple: -s -k "$KEYCHAIN_PASSWORD" "$KEYCHAIN_PATH"
security list-keychains -d user -s "$KEYCHAIN_PATH" "${ORIG_KEYCHAINS[@]}"

PROFILES_DIR="$HOME/Library/MobileDevice/Provisioning Profiles"
mkdir -p "$PROFILES_DIR"
PROFILE_UUID="$(security cms -D -i "$PROFILE_FILE" | plutil -extract UUID raw -)"
PROFILE_NAME="$(security cms -D -i "$PROFILE_FILE" | plutil -extract Name raw -)"
cp "$PROFILE_FILE" "$PROFILES_DIR/$PROFILE_UUID.mobileprovision"
echo "    Profile: $PROFILE_NAME ($PROFILE_UUID)"

echo "==> Archiving app (Release, device, build $BUILD_NUMBER)..."
cp "$PBX_PATH" "$PBX_BACKUP"
TEAM_ID="$TEAM_ID" PROFILE_NAME="$PROFILE_NAME" PBX_PATH="$PBX_PATH" python3 - <<'PY'
import os, re

pbx_path = os.environ["PBX_PATH"]
with open(pbx_path, "r", encoding="utf-8") as f:
    text = f.read()

team_id = os.environ["TEAM_ID"]
profile_name = os.environ["PROFILE_NAME"]

pattern = re.compile(
    r'(AA0000000000000000000C06 /\* Release \*/ = \{\s*isa = XCBuildConfiguration;\s*buildSettings = \{.*?)CODE_SIGN_STYLE = Automatic;',
    re.DOTALL,
)
replacement = (
    r'\1CODE_SIGN_STYLE = Manual;\n'
    f'\t\t\t\tCODE_SIGN_IDENTITY = "Apple Distribution";\n'
    f'\t\t\t\tDEVELOPMENT_TEAM = {team_id};\n'
    f'\t\t\t\tPROVISIONING_PROFILE_SPECIFIER = "{profile_name}";'
)
new_text, count = pattern.subn(replacement, text, count=1)
assert count == 1, "Failed to locate SoloBandUltra Release configuration in project.pbxproj"
with open(pbx_path, "w", encoding="utf-8") as f:
    f.write(new_text)
PY

ARCHIVE_PATH="$WORK_DIR/SoloBandUltra.xcarchive"
EXPORT_PATH="$WORK_DIR/export"

(
  cd "$PROJECT_DIR"
  xcodebuild archive \
    -project SoloBandUltra.xcodeproj \
    -scheme SoloBandUltra \
    -configuration Release \
    -destination 'generic/platform=iOS' \
    -archivePath "$ARCHIVE_PATH" \
    -derivedDataPath ./DerivedData-device \
    CURRENT_PROJECT_VERSION="$BUILD_NUMBER"
)

echo "==> Exporting IPA..."
cat > "$WORK_DIR/ExportOptions.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>method</key>
  <string>app-store-connect</string>
  <key>teamID</key>
  <string>$TEAM_ID</string>
  <key>signingStyle</key>
  <string>manual</string>
  <key>signingCertificate</key>
  <string>Apple Distribution</string>
  <key>provisioningProfiles</key>
  <dict>
    <key>$BUNDLE_ID</key>
    <string>$PROFILE_NAME</string>
  </dict>
  <key>uploadSymbols</key>
  <true/>
</dict>
</plist>
EOF

(
  cd "$PROJECT_DIR"
  xcodebuild -exportArchive \
    -archivePath "$ARCHIVE_PATH" \
    -exportPath "$EXPORT_PATH" \
    -exportOptionsPlist "$WORK_DIR/ExportOptions.plist"
)

IPA_FILE="$(find "$EXPORT_PATH" -maxdepth 1 -name '*.ipa' | head -n 1)"
[ -n "$IPA_FILE" ] || die "Export succeeded but no .ipa file was found in $EXPORT_PATH"

if [ "${SKIP_UPLOAD:-0}" = "1" ]; then
  OUT_IPA="$REPO_ROOT/SoloBandUltra-$BUILD_NUMBER.ipa"
  cp "$IPA_FILE" "$OUT_IPA"
  echo "==> SKIP_UPLOAD=1 set. Saved IPA to $OUT_IPA"
  exit 0
fi

echo "==> Uploading IPA to App Store Connect..."
KEY_DIR="$HOME/.appstoreconnect/private_keys"
mkdir -p "$KEY_DIR"
TARGET_KEY="$KEY_DIR/AuthKey_${APP_STORE_CONNECT_KEY_ID}.p8"
if [ ! -f "$TARGET_KEY" ]; then
  cp "$ASC_KEY_FILE" "$TARGET_KEY"
  COPIED_ASC_KEY="$TARGET_KEY"
fi

xcrun altool --upload-app \
  --type ios \
  --file "$IPA_FILE" \
  --apiKey "$APP_STORE_CONNECT_KEY_ID" \
  --apiIssuer "$APP_STORE_CONNECT_ISSUER_ID"

echo "==> Done! Build $BUILD_NUMBER uploaded to App Store Connect."
