#!/usr/bin/env bash
#
# release.sh — Verify, tag, and update Homebrew formula for walnut
#
# Usage:
#   ./scripts/release.sh [--dry-run] <new-version>
#
# Example:
#   ./scripts/release.sh --dry-run 0.2.0
#   ./scripts/release.sh 0.2.0
#
set -euo pipefail

RED=$'\033[0;31m'
GREEN=$'\033[0;32m'
YELLOW=$'\033[1;33m'
CYAN=$'\033[0;36m'
BOLD=$'\033[1m'
NC=$'\033[0m'

info()    { printf "${CYAN}▸${NC} %s\n" "$*"; }
success() { printf "${GREEN}✔${NC} %s\n" "$*"; }
warn()    { printf "${YELLOW}⚠${NC} %s\n" "$*"; }
die()     { printf "${RED}✖${NC} %s\n" "$*" >&2; exit 1; }

DRY_RUN=false
NEW_VERSION=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run)
      DRY_RUN=true
      shift
      ;;
    -h|--help)
      printf "Usage: %s [--dry-run] <new-version>\n" "$0"
      exit 0
      ;;
    *)
      NEW_VERSION="$1"
      shift
      ;;
  esac
done

[[ -n "$NEW_VERSION" ]] || die "Usage: $0 [--dry-run] <new-version>  (e.g. 0.2.0)"
[[ "$NEW_VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "Version must be in X.Y.Z format, got: $NEW_VERSION"

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO_ROOT"

OLD_VERSION=$(grep '^version = ' Cargo.toml | head -1 | sed 's/version = "\(.*\)"/\1/')
[[ -n "$OLD_VERSION" ]] || die "Could not read version from Cargo.toml"

info "Current version: ${BOLD}$OLD_VERSION${NC}  (from Cargo.toml)"
info "New version:     ${BOLD}$NEW_VERSION${NC}"
if [[ "$DRY_RUN" == "true" ]]; then
  info "Mode:            ${YELLOW}${BOLD}DRY-RUN (no commits, tags, or pushes will be made)${NC}"
fi

if [[ "$OLD_VERSION" == "$NEW_VERSION" ]]; then
  die "New version is the same as current ($OLD_VERSION)."
fi

if git tag -l "v$NEW_VERSION" | grep -q .; then
  die "Tag v$NEW_VERSION already exists."
fi

if ! git diff --quiet HEAD; then
  warn "Working tree has uncommitted changes."
  read -rp "Continue anyway? [y/N] " confirm
  [[ "$confirm" =~ ^[Yy]$ ]] || die "Aborted."
fi

cleanup_dry_run() {
  if [[ "$DRY_RUN" == "true" ]]; then
    info "Reverting local version bumps for dry-run ..."
    git checkout -- Cargo.toml Cargo.lock crates/walnut-server/Cargo.toml 2>/dev/null || true
  fi
}

if [[ "$DRY_RUN" == "true" ]]; then
  trap cleanup_dry_run EXIT
fi

# ── Step 1: Bump version ──────────────────────────────────────────────────────

info "Bumping version $OLD_VERSION → $NEW_VERSION ..."
python3 - "$OLD_VERSION" "$NEW_VERSION" <<'PY'
import sys
from pathlib import Path

old_v, new_v = sys.argv[1], sys.argv[2]
for filepath in ["Cargo.toml", "crates/walnut-server/Cargo.toml"]:
    p = Path(filepath)
    if p.exists():
        text = p.read_text(encoding="utf-8")
        updated = text.replace(f'version = "{old_v}"', f'version = "{new_v}"', 1)
        if updated != text:
            p.write_text(updated, encoding="utf-8")
PY
success "Version bumped in Cargo.toml"

# ── Step 2: Stable release verification ───────────────────────────────────────

info "Running workspace test suite ..."
cargo test --workspace -q
success "All workspace tests passed"

info "Running clippy lints ..."
cargo clippy --workspace --all-targets -q
success "Clippy passed"

info "Building release binary (walnut-tui) ..."
cargo build --release -p walnut-tui
success "Release binary built at target/release/walnut"

info "Smoke-testing release binary ..."
./target/release/walnut --version | grep -q "$NEW_VERSION" \
  || die "Binary --version output did not match $NEW_VERSION"
./target/release/walnut --help >/dev/null
success "Binary smoke tests passed"

if [[ "$DRY_RUN" == "true" ]]; then
  cleanup_dry_run
  trap - EXIT
  printf "\n${GREEN}${BOLD}✔ Dry run complete! All verification checks passed for v$NEW_VERSION.${NC}\n"
  printf "  No commits, tags, or Homebrew formula updates were created.\n\n"
  exit 0
fi

# ── Step 3: Commit & tag ──────────────────────────────────────────────────────

info "Committing and tagging v$NEW_VERSION ..."
git add Cargo.toml Cargo.lock crates/walnut-server/Cargo.toml Formula/
git commit -m "Release v$NEW_VERSION"
git tag "v$NEW_VERSION"
success "Committed and tagged v$NEW_VERSION"

# ── Step 4: Package & compute SHA256 (GitHub release assets vs local-only) ─────

ORIGIN_URL="$(git remote get-url origin 2>/dev/null || true)"
BRANCH="$(git rev-parse --abbrev-ref HEAD)"

ARM64_URL=""
ARM64_SHA=""
X64_URL=""
X64_SHA=""
LINUX_URL=""
LINUX_SHA=""
LINUX_ARM64_URL=""
LINUX_ARM64_SHA=""

if [[ -n "$ORIGIN_URL" ]]; then
  info "Pushing $BRANCH and tags to origin ..."
  git push origin "$BRANCH" --tags
  success "Pushed commit and tag v$NEW_VERSION"

  # Normalize git@github.com:owner/repo.git or https://github.com/owner/repo.git
  GH_SLUG=$(printf '%s' "$ORIGIN_URL" | sed -E 's#(git@github\.com:|https://github\.com/)##; s#\.git$##')
  BASE_DL="https://github.com/${GH_SLUG}/releases/download/v${NEW_VERSION}"
  ARM64_URL="${BASE_DL}/walnut-macos-arm64.tar.gz"
  X64_URL="${BASE_DL}/walnut-macos-x86_64.tar.gz"
  LINUX_URL="${BASE_DL}/walnut-linux-x86_64.tar.gz"
  LINUX_ARM64_URL="${BASE_DL}/walnut-linux-arm64.tar.gz"

  info "Waiting for GitHub Actions release binaries and checksums ..."
  ready=false
  for attempt in $(seq 1 36); do
    ARM64_SHA=$(curl -fsSL "${ARM64_URL}.sha256" 2>/dev/null | awk '{print $1}' || true)
    X64_SHA=$(curl -fsSL "${X64_URL}.sha256" 2>/dev/null | awk '{print $1}' || true)
    LINUX_SHA=$(curl -fsSL "${LINUX_URL}.sha256" 2>/dev/null | awk '{print $1}' || true)
    LINUX_ARM64_SHA=$(curl -fsSL "${LINUX_ARM64_URL}.sha256" 2>/dev/null | awk '{print $1}' || true)
    if [[ ${#ARM64_SHA} -eq 64 && ${#X64_SHA} -eq 64 && ${#LINUX_SHA} -eq 64 && ${#LINUX_ARM64_SHA} -eq 64 ]]; then
      ready=true
      break
    fi
    info "Waiting for release assets from GitHub Actions (attempt $attempt/36) ..."
    sleep 10
  done
  [[ "$ready" == "true" ]] || die "Timed out waiting for GitHub Actions release assets at ${BASE_DL}"
  success "Fetched SHA256 checksums for all 4 pre-built binaries"
else
  info "No git remote 'origin' found — packaging local pre-built binary tarball ..."
  mkdir -p .releases
  LOCAL_TAR="${REPO_ROOT}/.releases/walnut-v${NEW_VERSION}.tar.gz"
  TMPDIST="$(mktemp -d)"
  trap 'rm -rf "$TMPDIST"' EXIT
  cp target/release/walnut "$TMPDIST/walnut"
  cp setup.sh "$TMPDIST/setup.sh"
  tar -czf "$LOCAL_TAR" -C "$TMPDIST" walnut setup.sh
  LOCAL_URL="file://${LOCAL_TAR}"
  LOCAL_SHA=$(shasum -a 256 "$LOCAL_TAR" | awk '{print $1}')
  if [[ "$(uname -s)" == "Darwin" && "$(uname -m)" == "arm64" ]]; then
    ARM64_URL="$LOCAL_URL"
    ARM64_SHA="$LOCAL_SHA"
  elif [[ "$(uname -s)" == "Darwin" ]]; then
    X64_URL="$LOCAL_URL"
    X64_SHA="$LOCAL_SHA"
  elif [[ "$(uname -m)" == "aarch64" || "$(uname -m)" == "arm64" ]]; then
    LINUX_ARM64_URL="$LOCAL_URL"
    LINUX_ARM64_SHA="$LOCAL_SHA"
  else
    LINUX_URL="$LOCAL_URL"
    LINUX_SHA="$LOCAL_SHA"
  fi
  success "Local binary tarball SHA256: $LOCAL_SHA"
fi

# ── Step 5: Update Formula/walnut.rb ──────────────────────────────────────────

info "Updating Formula/walnut.rb ..."
python3 - "$NEW_VERSION" "$ARM64_URL" "$ARM64_SHA" "$X64_URL" "$X64_SHA" "$LINUX_URL" "$LINUX_SHA" "$LINUX_ARM64_URL" "$LINUX_ARM64_SHA" <<'PY'
import re
import sys
from pathlib import Path

new_v, arm_u, arm_s, x64_u, x64_s, lin_u, lin_s, larm_u, larm_s = sys.argv[1:10]
p = Path("Formula/walnut.rb")
text = p.read_text(encoding="utf-8")
text = re.sub(r'version ".*"', f'version "{new_v}"', text, count=1)

def replace_block(src: str, marker: str, url: str, sha: str) -> str:
    if not url or not sha:
        return src
    pattern = rf'({re.escape(marker)}\s*\n\s*url ")[^"]*("\s*\n\s*sha256 ")[a-f0-9]{{64}}(")'
    return re.sub(pattern, rf'\g<1>{url}\g<2>{sha}\g<3>', src, count=1)

text = replace_block(text, "on_arm do", arm_u, arm_s)
text = replace_block(text, "on_intel do", x64_u, x64_s)
# Update the second on_intel block (inside on_linux) explicitly
if lin_u and lin_s:
    text = re.sub(
        r'(on_linux do\s*\n\s*on_intel do\s*\n\s*url ")[^"]*("\s*\n\s*sha256 ")[a-f0-9]{64}(")',
        rf'\g<1>{lin_u}\g<2>{lin_s}\g<3>',
        text,
        count=1,
    )

if larm_u and larm_s:
    if re.search(r'on_linux do\s*\n(?:.*?\n)*?\s*on_arm do', text):
        text = re.sub(
            r'(on_linux do\s*\n(?:.*?\n)*?\s*on_arm do\s*\n\s*url ")[^"]*("\s*\n\s*sha256 ")[a-f0-9]{64}(")',
            rf'\g<1>{larm_u}\g<2>{larm_s}\g<3>',
            text,
            count=1,
        )
    else:
        # Insert on_arm block under on_linux when absent (e.g. upgrading from v0.1.9 formula)
        arm_block = (
            f'    on_arm do\n'
            f'      url "{larm_u}"\n'
            f'      sha256 "{larm_s}"\n'
            f'    end\n'
        )
        text = re.sub(
            r'(on_linux do\s*\n)',
            rf'\g<1>{arm_block}',
            text,
            count=1,
        )

p.write_text(text, encoding="utf-8")
PY

git add Formula/walnut.rb
git commit -m "Update homebrew formula for v$NEW_VERSION"
if [[ -n "$ORIGIN_URL" ]]; then
  git push origin "$BRANCH"
fi
success "Formula/walnut.rb updated"

# ── Step 6: Sync Homebrew tap (if tapped locally) ───────────────────────────────

BREW_REPO="$(brew --repository 2>/dev/null || true)"
TAP_DIR=""
if [[ -n "$BREW_REPO" ]]; then
  TAP_DIR=$(find "$BREW_REPO/Library/Taps" -maxdepth 2 -type d -name "homebrew-walnut" 2>/dev/null | head -1 || true)
fi

if [[ -n "$TAP_DIR" && -d "$TAP_DIR" ]]; then
  info "Checking formula style ..."
  brew style Formula/walnut.rb >/dev/null 2>&1 || warn "brew style reported warnings on Formula/walnut.rb"
  info "Syncing homebrew tap at $TAP_DIR ..."
  mkdir -p "$TAP_DIR/Formula"
  cp Formula/walnut.rb "$TAP_DIR/Formula/walnut.rb"
  (
    cd "$TAP_DIR"
    git add Formula/walnut.rb
    git commit -m "Update walnut to v$NEW_VERSION" || true
    if git remote get-url origin >/dev/null 2>&1; then
      git push origin HEAD || warn "Tap git push failed or already up to date"
    fi
  )
  success "Homebrew tap synced"
else
  warn "No local homebrew-walnut tap found."
fi

# ── Step 7: Clean up older release builds & target files ──────────────────────

if [[ -d "target" ]]; then
  info "Removing target/ build artifacts ..."
  rm -rf target
  success "Removed target/"
fi

if [[ -d ".releases" ]]; then
  info "Removing older local release tarballs ..."
  find .releases -maxdepth 1 -type f -name 'walnut-v*.tar.gz' ! -name "walnut-v${NEW_VERSION}.tar.gz" -delete
fi

if command -v brew >/dev/null 2>&1 && brew list walnut >/dev/null 2>&1; then
  info "Pruning older Homebrew versions of walnut ..."
  brew cleanup walnut >/dev/null 2>&1 || true
fi

# ── Step 8: Schedule background Homebrew upgrade (1-minute delay) ─────────────

if [[ -n "$ORIGIN_URL" ]] && command -v brew >/dev/null 2>&1; then
  UPGRADE_LOG="/tmp/walnut-brew-upgrade.log"
  nohup bash -c "sleep 60 && brew update && brew upgrade walnut" >"$UPGRADE_LOG" 2>&1 &
  UPGRADE_PID=$!
  disown "$UPGRADE_PID" 2>/dev/null || true
  info "Scheduled background 'brew upgrade walnut' in 1 minute (PID $UPGRADE_PID, log: $UPGRADE_LOG)"
fi

# ── Done ──────────────────────────────────────────────────────────────────────

printf "\n${GREEN}${BOLD}🎉 Release v$NEW_VERSION complete!${NC}\n\n"
if [[ -n "$ORIGIN_URL" ]]; then
  printf "  Homebrew (tap):   brew update && brew upgrade walnut\n"
fi
printf "  Homebrew (local): brew install --formula ./Formula/walnut.rb\n"
printf "  Test formula:     brew test walnut\n\n"
