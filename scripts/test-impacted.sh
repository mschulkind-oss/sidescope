#!/usr/bin/env bash
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

BASE=""
DRY_RUN=0
RUN_VISUAL=0
NO_VISUAL=0
FILES_OVERRIDE=""

usage() {
  cat <<'EOF'
Usage: scripts/test-impacted.sh [--base <ref>] [--dry-run] [--visual] [--no-visual] [--files "<paths>"]

Maps changed files (working tree if dirty, otherwise git diff <base>...HEAD) to
the impacted Rust unit/integration tests, shell script tests, and visual suites.
By default runs impacted Rust + script tests (pass --visual to also run impacted
visual suites, or --no-visual to force-skip visual suites).
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --base)
      BASE=${2:?missing --base ref}
      shift 2
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    --visual)
      RUN_VISUAL=1
      shift
      ;;
    --no-visual)
      NO_VISUAL=1
      shift
      ;;
    --files)
      FILES_OVERRIDE=${2:-}
      shift 2
      ;;
    --help|-h)
      usage
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
done

collect_changed_files() {
  if [[ -n "$FILES_OVERRIDE" ]]; then
    printf '%s\n' "$FILES_OVERRIDE" | tr ' ' '\n' | sed '/^$/d' | sort -u
    return
  fi
  local dirty
  dirty=$(git status --porcelain --untracked-files=all)
  if [[ -n "$dirty" ]]; then
    {
      git diff --name-only
      git diff --cached --name-only
      git ls-files --others --exclude-standard
    } | sed '/^$/d' | sort -u
    return
  fi
  if [[ -z "$BASE" ]]; then
    if git rev-parse --verify -q origin/main >/dev/null 2>&1 && [[ "$(git rev-parse HEAD)" != "$(git rev-parse origin/main)" ]]; then
      BASE="origin/main"
    elif git rev-parse --verify -q HEAD~1 >/dev/null 2>&1; then
      BASE="HEAD~1"
    else
      BASE="HEAD"
    fi
  fi
  if [[ "$BASE" == "HEAD" ]]; then
    git diff-tree --no-commit-id --name-only -r HEAD | sort -u
  else
    git diff --name-only "${BASE}...HEAD" | sort -u
  fi
}

mapfile -t CHANGED < <(collect_changed_files)
if [[ ${#CHANGED[@]} -eq 0 ]]; then
  echo "No changed files detected; nothing to run."
  exit 0
fi

full_ci=0
run_lib_all=0
declare -A lib_filters=()
declare -A test_crates=()
declare -A script_tests=()
declare -A visual_suites=()
run_layer_shell_unit=0
run_layer_shell_build=0

for path in "${CHANGED[@]}"; do
  case "$path" in
    CHANGELOG.md)
      script_tests[scripts/test-changelog-section.sh]=1
      script_tests[scripts/test-release.sh]=1
      ;;
    docs/*|*.md|LICENSE|NOTICE|README*|roadmap.md|config.example.toml)
      ;;
    Cargo.toml|Cargo.lock|flake.nix|flake.lock|Justfile|scripts/test-impacted.sh)
      full_ci=1
      ;;
    src/chart*|tests/charts/*|tests/charts.rs|tests/common/charts.rs|tests/fixtures/charts/*|examples/charts/*)
      lib_filters[chart]=1
      test_crates[charts]=1
      test_crates[charts_cli]=1
      visual_suites[charts]=1
      ;;
    tests/charts_cli/*|tests/charts_cli.rs)
      lib_filters[chart_cli]=1
      test_crates[charts_cli]=1
      ;;
    src/density.rs|scripts/visual/density.sh|tests/fixtures/screen-fit-*)
      lib_filters[density]=1
      visual_suites[density]=1
      ;;
    src/theme.rs|scripts/visual/themes.sh)
      lib_filters[theme]=1
      visual_suites[themes]=1
      ;;
    src/layer_shell.rs|scripts/visual/layer-shell.sh|scripts/visual-layer-shell.sh)
      run_layer_shell_unit=1
      run_layer_shell_build=1
      visual_suites[layer-shell]=1
      ;;
    src/cli.rs|tests/app/*|tests/app.rs)
      lib_filters[cli]=1
      test_crates[app]=1
      ;;
    src/dashboard.rs|src/plot.rs|src/sensors.rs|src/weather.rs|src/process.rs)
      mod_name=${path#src/}
      mod_name=${mod_name%.rs}
      lib_filters[$mod_name]=1
      test_crates[app]=1
      visual_suites[smoke]=1
      visual_suites[scenarios]=1
      ;;
    src/lib.rs)
      run_lib_all=1
      test_crates[app]=1
      visual_suites[smoke]=1
      visual_suites[scenarios]=1
      ;;
    src/main.rs)
      run_lib_all=1
      test_crates[app]=1
      visual_suites[smoke]=1
      visual_suites[scenarios]=1
      ;;
    scripts/dev-watch.sh|scripts/test-dev-watch.sh)
      script_tests[scripts/test-dev-watch.sh]=1
      ;;
    scripts/deploy.sh|scripts/test-deploy.sh)
      script_tests[scripts/test-deploy.sh]=1
      ;;
    scripts/native-env.sh|scripts/doctor.sh|scripts/test-dev-tools.sh)
      script_tests[scripts/test-dev-tools.sh]=1
      ;;
    scripts/test-release.sh|scripts/release-version.sh|scripts/github-repo-of.sh)
      script_tests[scripts/test-release.sh]=1
      script_tests[scripts/test-changelog-section.sh]=1
      ;;
    scripts/changelog-section.sh|scripts/test-changelog-section.sh)
      script_tests[scripts/test-changelog-section.sh]=1
      ;;
    tools/release-gate/*|scripts/test-release-gate.sh)
      script_tests[scripts/test-release-gate.sh]=1
      ;;
    scripts/visual/lib.sh|scripts/visual-run.sh|scripts/visual-test.sh)
      visual_suites[smoke]=1
      visual_suites[scenarios]=1
      visual_suites[themes]=1
      visual_suites[density]=1
      visual_suites[charts]=1
      ;;
    scripts/visual/smoke.sh)
      visual_suites[smoke]=1
      ;;
    scripts/visual/scenarios.sh)
      visual_suites[scenarios]=1
      ;;
    tests/fixtures/*)
      run_lib_all=1
      test_crates[app]=1
      visual_suites[smoke]=1
      ;;
    *)
      run_lib_all=1
      test_crates[app]=1
      test_crates[charts]=1
      test_crates[charts_cli]=1
      ;;
  esac
done

rust_cmds=()
if [[ "$full_ci" == 1 ]]; then
  rust_cmds+=("cargo fmt --check")
  rust_cmds+=("cargo clippy --all-targets -- -D warnings")
  rust_cmds+=("cargo test")
  script_tests[scripts/test-dev-tools.sh]=1
  script_tests[scripts/test-dev-watch.sh]=1
  script_tests[scripts/test-deploy.sh]=1
  script_tests[scripts/test-release.sh]=1
  script_tests[scripts/test-changelog-section.sh]=1
  script_tests[scripts/test-release-gate.sh]=1
  if [[ "$RUN_VISUAL" == 1 && "$NO_VISUAL" == 0 ]]; then
    visual_suites[smoke]=1
    visual_suites[scenarios]=1
    visual_suites[themes]=1
    visual_suites[density]=1
    visual_suites[charts]=1
  fi
else
  if [[ "$run_lib_all" == 1 ]]; then
    rust_cmds+=("cargo test --lib")
  elif [[ ${#lib_filters[@]} -gt 0 ]]; then
    for f in $(printf '%s\n' "${!lib_filters[@]}" | sort); do
      rust_cmds+=("cargo test --lib $f")
    done
  fi
  for tc in $(printf '%s\n' "${!test_crates[@]}" | sort); do
    rust_cmds+=("cargo test --test $tc")
  done
  if [[ "$run_layer_shell_unit" == 1 ]]; then
    rust_cmds+=("cargo test --features layer-shell layer_shell")
  fi
fi

vis_list=()
if [[ "$RUN_VISUAL" == 1 && "$NO_VISUAL" == 0 && ${#visual_suites[@]} -gt 0 ]]; then
  for vs in $(printf '%s\n' "${!visual_suites[@]}" | sort); do
    vis_list+=("$vs")
  done
fi

script_list=()
for sc in $(printf '%s\n' "${!script_tests[@]}" | sort); do
  script_list+=("$sc")
done

if [[ ${#rust_cmds[@]} -eq 0 && ${#script_list[@]} -eq 0 && ${#vis_list[@]} -eq 0 ]]; then
  echo "No code/test changes detected; nothing to run."
  exit 0
fi

echo "Changed files (${#CHANGED[@]}):"
printf '  %s\n' "${CHANGED[@]}"
echo "Impacted plan:"
for cmd in "${rust_cmds[@]}"; do
  echo "  [rust] $cmd"
done
for sc in "${script_list[@]}"; do
  echo "  [script] bash $sc"
done
if [[ ${#vis_list[@]} -gt 0 ]]; then
  if [[ "$run_layer_shell_build" == 1 ]]; then
    echo "  [visual] cargo build --features layer-shell && bash scripts/visual-run.sh ${vis_list[*]}"
  else
    echo "  [visual] cargo build && bash scripts/visual-run.sh ${vis_list[*]}"
  fi
fi

if [[ "$DRY_RUN" == 1 ]]; then
  exit 0
fi

if [[ ${#rust_cmds[@]} -gt 0 || ${#vis_list[@]} -gt 0 ]]; then
  native_script="set -euo pipefail"
  for cmd in "${rust_cmds[@]}"; do
    native_script="$native_script; $cmd"
  done
  if [[ ${#vis_list[@]} -gt 0 ]]; then
    native_script="$native_script; bash scripts/doctor.sh --visual"
    if [[ "$run_layer_shell_build" == 1 ]]; then
      native_script="$native_script; cargo build --features layer-shell"
    else
      native_script="$native_script; cargo build"
    fi
    native_script="$native_script; bash scripts/visual-run.sh ${vis_list[*]}"
  fi
  ./scripts/native-env.sh bash -c "$native_script"
fi

if [[ ${#script_list[@]} -gt 0 ]]; then
  pids=()
  failed=0
  for sc in "${script_list[@]}"; do
    bash "$sc" &
    pids+=($!)
  done
  for pid in "${pids[@]}"; do
    wait "$pid" || failed=1
  done
  if [[ "$failed" -ne 0 ]]; then
    exit 1
  fi
fi
