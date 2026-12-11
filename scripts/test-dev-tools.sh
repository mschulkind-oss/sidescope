#!/usr/bin/env bash
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# The host side must not inherit a Nix target directory from an old shell.
HOST_OUTPUT=$(env -u YOLO_HOST_DIR -u IN_NIX_SHELL CARGO_TARGET_DIR="$TMP/shared" \
  bash scripts/native-env.sh bash -c 'printf "%s" "$CARGO_TARGET_DIR"')
[[ "$HOST_OUTPUT" == "$ROOT/target/host" ]]

# Already inside a Nix shell: keep its target and do not enter Nix again.
NIX_OUTPUT=$(IN_NIX_SHELL=impure YOLO_HOST_DIR=/fake CARGO_TARGET_DIR="$TMP/nix" \
  bash scripts/native-env.sh bash -c 'printf "%s" "$CARGO_TARGET_DIR"')
[[ "$NIX_OUTPUT" == "$TMP/nix" ]]

# The jail side delegates to Nix, not to host pkg-config or a shared target.
mkdir "$TMP/bin"
cat > "$TMP/bin/nix" <<'MOCK'
#!/usr/bin/env bash
printf '%s\n' "$*" > "$MOCK_LOG"
printf '%s' "${LD_LIBRARY_PATH:-}" > "$MOCK_LD_LOG"
printf '%s' "${BASH_ENV:-}" > "$MOCK_BASH_ENV_LOG"
MOCK
chmod +x "$TMP/bin/nix"
MOCK_LOG="$TMP/call" MOCK_LD_LOG="$TMP/ld" MOCK_BASH_ENV_LOG="$TMP/bash_env" PATH="$TMP/bin:$PATH" \
  YOLO_HOST_DIR=/fake LD_LIBRARY_PATH=/usr/local/lib/yolo-ld BASH_ENV="$TMP/fake-bash-env.sh" \
  env -u IN_NIX_SHELL bash scripts/native-env.sh cargo build
[[ "$(< "$TMP/call")" == 'develop --command cargo build' ]]
[[ -z "$(< "$TMP/ld")" ]]
[[ -z "$(< "$TMP/bash_env")" ]]

# A host without native dependencies must receive a diagnostic, not a silent Nix fallback.
mkdir "$TMP/empty"
if env -u YOLO_HOST_DIR -u IN_NIX_SHELL PATH="$TMP/empty" \
    "$BASH" scripts/doctor.sh --build > "$TMP/doctor-output" 2>&1; then
  echo 'doctor unexpectedly passed without the native build toolchain' >&2
  exit 1
fi
grep -q 'missing' "$TMP/doctor-output"
if env -u YOLO_HOST_DIR -u IN_NIX_SHELL PATH="$TMP/empty" \
    "$BASH" scripts/doctor.sh --live > "$TMP/live-output" 2>&1; then
  echo 'live doctor unexpectedly passed without tokenbadger' >&2
  exit 1
fi
grep -q 'missing tokenbadger' "$TMP/live-output"

# Impact-based test targeting maps changed files deterministically.
docs_plan=$(bash scripts/test-impacted.sh --dry-run --files "docs/guide.md")
echo "$docs_plan" | grep -q 'No code/test changes detected'

chart_plan=$(bash scripts/test-impacted.sh --dry-run --visual --files "src/chart/view.rs")
echo "$chart_plan" | grep -q '\[rust\] cargo test --lib chart'
echo "$chart_plan" | grep -q '\[rust\] cargo test --test charts'
echo "$chart_plan" | grep -q '\[visual\] .*charts'

density_plan=$(bash scripts/test-impacted.sh --dry-run --visual --files "src/density.rs")
echo "$density_plan" | grep -q '\[rust\] cargo test --lib density'
echo "$density_plan" | grep -q '\[visual\] .*density'

layer_plan=$(bash scripts/test-impacted.sh --dry-run --visual --files "src/layer_shell.rs")
echo "$layer_plan" | grep -q '\[rust\] cargo test --features layer-shell layer_shell'
echo "$layer_plan" | grep -q '\[visual\] cargo build --features layer-shell .*layer-shell'

cargo_plan=$(bash scripts/test-impacted.sh --dry-run --files "Cargo.toml")
echo "$cargo_plan" | grep -q '\[rust\] cargo test'
echo "$cargo_plan" | grep -q '\[script\] bash scripts/test-dev-tools.sh'

printf 'native environment routing and dependency diagnostics: passed\n'
