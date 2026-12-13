#!/usr/bin/env bash
# Exercise versionless `just release` in an isolated repository with a bare origin and mocked gh.
# Never tag or push the workspace.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

mkdir -p "$TMP/bin" "$TMP/repo/scripts"
cat > "$TMP/bin/gh" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$GH_LOG"
exit "${GH_EXIT:-0}"
MOCK
chmod +x "$TMP/bin/gh"

REAL_JUST=$(command -v just)
if command -v mise >/dev/null 2>&1; then
  installed=$(mise where just 2>/dev/null || :)
  if [[ -x "$installed/just" ]]; then REAL_JUST="$installed/just"; fi
fi
export GH_LOG="$TMP/gh-calls" PATH="$TMP/bin:$PATH"
: > "$GH_LOG"

unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_OBJECT_DIRECTORY \
  GIT_ALTERNATE_OBJECT_DIRECTORIES GIT_COMMON_DIR GIT_NAMESPACE GIT_PREFIX \
  GIT_CEILING_DIRECTORIES
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

git init -q --bare "$TMP/origin.git"
git init -q -b main "$TMP/repo"
cd "$TMP/repo"
git config user.name 'Release Test'
git config user.email 'release-test@example.invalid'

cp "$ROOT/Justfile" .
cp "$ROOT/scripts/release-version.sh" scripts/
cp "$ROOT/scripts/changelog-section.sh" scripts/
cp "$ROOT/scripts/github-repo-of.sh" scripts/
printf '[package]\nname = "sidescope"\nversion = "0.1.0"\n' > Cargo.toml
cat > CHANGELOG.md <<'EOF'
# Changelog

## [0.1.0] - 2026-11-19

### Added

**Initial release.** Added the core Sidescope Wayland sidebar.
EOF
git add -A
git commit -qm 'initial release'
git remote add origin "$TMP/origin.git"
git push -q -u origin main

baseline=$(git status --porcelain --untracked-files=all)
head=$(git rev-parse HEAD)

expect_failure() {
  local want_code=$1
  local message=$2
  shift 2
  local rc=0
  "$@" > "$TMP/output" 2>&1 || rc=$?
  if [[ "$rc" -eq 0 ]]; then
    echo "Release unexpectedly passed: $message" >&2
    exit 1
  fi
  if [[ "$want_code" != "-" && "$rc" -ne "$want_code" ]]; then
    cat "$TMP/output" >&2
    echo "Expected exit $want_code, got $rc for: $message" >&2
    exit 1
  fi
  if ! grep -Fq "$message" "$TMP/output"; then
    cat "$TMP/output" >&2
    echo "Missing rejection '$message'" >&2
    exit 1
  fi
}

expect_unchanged() {
  [[ "$(git status --porcelain --untracked-files=all)" == "$baseline" ]]
  [[ "$(git rev-parse HEAD)" == "$head" ]]
  [[ -z "$(git tag --list)" ]]
  [[ -z "$(git --git-dir="$TMP/origin.git" tag --list)" ]]
  [[ ! -s "$GH_LOG" ]]
}

# 1. Version argument is refused with exit 2.
expect_failure 2 "takes no version" "$REAL_JUST" release 0.1.0
expect_unchanged

# 2. Dirty working tree is refused.
printf 'dirty\n' > scratch
expect_failure 1 "working tree is dirty" "$REAL_JUST" release
rm scratch
expect_unchanged

# 3. Cargo.toml version mismatch is refused.
printf '[package]\nname = "sidescope"\nversion = "0.2.0"\n' > Cargo.toml
git commit -qm 'mismatch cargo version' Cargo.toml
git push -q origin main
expect_failure 1 "does not match Cargo.toml package version 0.2.0" "$REAL_JUST" release
printf '[package]\nname = "sidescope"\nversion = "0.1.0"\n' > Cargo.toml
git commit -qm 'restore cargo version' Cargo.toml
git push -q origin main
head=$(git rev-parse HEAD)
expect_unchanged

# 4. HEAD not on origin/main is refused.
printf 'ahead\n' > ahead.txt
git add ahead.txt
git commit -qm 'local only'
expect_failure 1 "is not contained in origin/main" "$REAL_JUST" release
git reset --hard -q "$head"
expect_unchanged

# 5. Invalid changelog section is refused.
cat > CHANGELOG.md <<'EOF'
# Changelog

## [0.1.0] - 2026-11-19

TBD.
EOF
git commit -qm 'stub changelog' CHANGELOG.md
git push -q origin main
expect_failure 1 "no usable section" "$REAL_JUST" release
cat > CHANGELOG.md <<'EOF'
# Changelog

## [0.1.0] - 2026-11-19

### Added

**Initial release.** Added the core Sidescope Wayland sidebar.
EOF
git commit -qm 'restore changelog' CHANGELOG.md
git push -q origin main
head=$(git rev-parse HEAD)
expect_unchanged

# 6. Already-tagged version at another commit refuses with empty vs [Unreleased] content messaging.
git tag -a v0.1.0 -m "v0.1.0" HEAD
git push -q origin refs/tags/v0.1.0
git tag -d v0.1.0 >/dev/null
printf 'note\n' > note.txt
git add note.txt
git commit -qm 'advance main'
git push -q origin main
head=$(git rev-parse HEAD)
expect_failure 1 "nothing is under [Unreleased]" "$REAL_JUST" release

cat > CHANGELOG.md <<'EOF'
# Changelog

## [Unreleased]

- Follow-up fix.

## [0.1.0] - 2026-11-19

### Added

**Initial release.** Added the core Sidescope Wayland sidebar.
EOF
git commit -qm 'unreleased note' CHANGELOG.md
git push -q origin main
head=$(git rev-parse HEAD)
expect_failure 1 "[Unreleased] holds the changes since" "$REAL_JUST" release

# Clean up tag and test happy path dispatch without creating any local tag.
git push -q origin :refs/tags/v0.1.0
"$REAL_JUST" release > "$TMP/output" 2>&1
grep -Fq "Release request submitted for v0.1.0 at $head" "$TMP/output"
grep -qx "workflow run release-request.yml --ref main -f version=0.1.0 -f sha=$head" "$GH_LOG"
[[ -z "$(git tag --list)" ]]
[[ -z "$(git --git-dir="$TMP/origin.git" tag --list)" ]]

printf 'versionless release request checks: passed\n'
