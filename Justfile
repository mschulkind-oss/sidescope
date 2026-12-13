default:
    @just --list

setup:
    ./scripts/native-env.sh cargo fetch

doctor:
    ./scripts/native-env.sh bash scripts/doctor.sh

doctor-visual:
    ./scripts/native-env.sh bash scripts/doctor.sh --visual

build:
    ./scripts/native-env.sh bash -c 'bash scripts/doctor.sh --build && cargo build'

dev:
    ./scripts/native-env.sh bash scripts/doctor.sh --live
    ./scripts/native-env.sh bash scripts/dev-watch.sh

demo:
    ./scripts/native-env.sh bash -c 'bash scripts/doctor.sh --build && cargo run -- --report tests/fixtures/usage.json'

run *args:
    ./scripts/native-env.sh cargo run -- {{ args }}

check: format lint test

check-ci: lint-ci test

format:
    ./scripts/native-env.sh cargo fmt

lint:
    ./scripts/native-env.sh cargo clippy --all-targets -- -D warnings

lint-ci:
    ./scripts/native-env.sh bash -c 'cargo fmt --check && cargo clippy --all-targets -- -D warnings'

test-unit *args:
    ./scripts/native-env.sh cargo test --lib {{ args }}

test-rust *args:
    ./scripts/native-env.sh cargo test {{ args }}

test-scripts:
    #!/usr/bin/env bash
    set -euo pipefail
    scripts=(scripts/test-dev-tools.sh scripts/test-dev-watch.sh scripts/test-deploy.sh scripts/test-release.sh scripts/test-changelog-section.sh scripts/test-release-gate.sh)
    declare -A pids=()
    for sc in "${scripts[@]}"; do
      bash "$sc" &
      pids[$sc]=$!
    done
    failed=0
    for sc in "${scripts[@]}"; do
      if ! wait "${pids[$sc]}"; then
        echo "FAILED: $sc" >&2
        failed=1
      fi
    done
    exit "$failed"

test:
    ./scripts/native-env.sh cargo test
    just test-scripts

test-impacted *args:
    bash scripts/test-impacted.sh {{ args }}

# Regenerate the checked-in key matrix from the built binary.
charts-matrix:
    ./scripts/native-env.sh bash -c 'cargo build && bash scripts/charts-matrix.sh "$CARGO_TARGET_DIR/debug/sidescope"'

test-visual *suites:
    #!/usr/bin/env bash
    set -euo pipefail
    args="{{ suites }}"
    if [[ " $args " == *" --list "* || " $args " == *" --help "* || " $args " == *" -h "* ]]; then
      bash scripts/visual-run.sh $args
      exit 0
    fi
    build_cmd="cargo build"
    if [[ " $args " == *" layer-shell "* || " $args " == *" --with-layer-shell "* ]]; then
      build_cmd="cargo build --features layer-shell"
    fi
    ./scripts/native-env.sh bash -c "bash scripts/doctor.sh --visual && $build_cmd && bash scripts/visual-run.sh $args"

# Install this checkout for the current user: a release binary in $XDG_BIN_HOME
# or ~/.local/bin. No root, no system prefix, no edits to your configuration.
# `just release` is the separate pre-tag release request path.
deploy:
    ./scripts/native-env.sh bash scripts/doctor.sh --build
    bash scripts/deploy.sh install

uninstall:
    bash scripts/deploy.sh uninstall

# Request a release of CHANGELOG.md's newest dated section, for this exact commit.
# Takes no version argument: renames [Unreleased] -> [X.Y.Z] - YYYY-MM-DD in CHANGELOG.md,
# commits, pushes to main, and runs `just release`. See docs/reference/release-process.md.
release *args:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -n {{ quote(args) }} ]; then
        if v="$(sh scripts/release-version.sh 2>/dev/null)"; then
            echo "✗ 'just release' takes no version; it releases $v from CHANGELOG.md — run 'just release' with no argument." >&2
        else
            echo "✗ 'just release' takes no version; it reads it from CHANGELOG.md's newest dated section — run 'just release' with no argument." >&2
        fi
        exit 2
    fi
    if ! v="$(sh scripts/release-version.sh)"; then
        echo "  No release request was sent." >&2
        exit 1
    fi
    echo "Releasing v$v, CHANGELOG.md's newest dated section."
    if [ -n "$(git status --porcelain --untracked-files=all)" ]; then
        echo "✗ the working tree is dirty — commit or stash first. No release request was sent." >&2
        git status --short >&2
        exit 1
    fi
    package_version=$(awk -F '"' '/^\[package\]/{package=1; next} /^\[/{package=0} package && /^version = /{print $2; exit}' Cargo.toml)
    if [ "$v" != "$package_version" ]; then
        echo "✗ Version $v in CHANGELOG.md does not match Cargo.toml package version $package_version. No release request was sent." >&2
        exit 1
    fi
    sha="$(git rev-parse HEAD)"
    if ! git fetch --quiet --prune origin main; then
        echo "✗ could not refresh origin/main — restore connectivity and retry. No release request was sent." >&2
        exit 1
    fi
    if ! git merge-base --is-ancestor "$sha" FETCH_HEAD; then
        echo "✗ HEAD ($sha) is not contained in origin/main — push/merge this exact commit first." >&2
        echo "  No release request was sent and no newer main commit will be substituted." >&2
        exit 1
    fi
    if ! refs="$(git ls-remote origin "refs/tags/v$v" "refs/tags/v$v^{}")"; then
        echo "✗ could not ask origin whether v$v is already tagged — restore connectivity and retry. No release request was sent." >&2
        exit 1
    fi
    if [ -n "$refs" ]; then
        tagged="$(printf '%s\n' "$refs" | awk -v peeled="refs/tags/v$v^{}" '$2 == peeled { print $1 }')"
        [ -n "$tagged" ] || tagged="$(printf '%s\n' "$refs" | awk 'NR == 1 { print $1 }')"
        if [ "$tagged" = "$sha" ]; then
            echo "v$v is already tagged at HEAD; requesting it again, which only a tag-only release can resume (docs/reference/release-process.md)."
        elif [ "$(sh scripts/release-version.sh --unreleased)" = content ]; then
            echo "✗ v$v, CHANGELOG.md's newest dated section, is already tagged at $tagged, and [Unreleased] holds the changes since — rename '## [Unreleased]' to '## [X.Y.Z] - $(date -u +%Y-%m-%d)' for the next version, commit, and run 'just release' again. No release request was sent." >&2
            exit 1
        else
            echo "✗ v$v, CHANGELOG.md's newest dated section, is already tagged at $tagged, and nothing is under [Unreleased] — there is nothing new to release. No release request was sent." >&2
            exit 1
        fi
    fi
    if ! sh scripts/changelog-section.sh "$v" >/dev/null; then
        echo "✗ CHANGELOG.md has no usable section for $v — write and commit it, then retry. No release request was sent." >&2
        exit 1
    fi
    repo="$(sh scripts/github-repo-of.sh)"
    if ! gh workflow run release-request.yml ${repo:+--repo "$repo"} --ref main -f "version=$v" -f "sha=$sha"; then
        echo "✗ could not submit the release request — check gh authentication and Actions permissions, then retry. No tag was created by this command." >&2
        exit 1
    fi
    echo "Release request submitted for v$v at $sha."
    echo "Inspect Actions: gh run list ${repo:+--repo "$repo" }--workflow release-request.yml --limit 5"

# Local tags only; does not contact the remote or assume a first release exists.
last-release:
    @git tag --list 'v[0-9]*' --sort=-version:refname | sed -n '1p'

done:
    just check-ci
    test -z "$(git status --porcelain)"
