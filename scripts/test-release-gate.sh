#!/usr/bin/env bash
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
exec python3 -m unittest discover -s "$ROOT/tools/release-gate" -p 'test_*.py' -v
