# Read-only pre-tag CI proof

`release_gate.py` waits for a successful regular CI run for one frozen commit: a `push` run on
`main`, or a SHA-scoped `workflow_dispatch` run. It never creates refs or releases, never invokes
`git`, and dispatches `ci.yml` only when `--dispatch-on-missing` is passed.

```console
python3 tools/release-gate/release_gate.py --repo OWNER/REPO --sha FULL_SHA --timeout 60m --poll-interval 15s
```

`--repo` and a full 40-hex `--sha` are required. The default total deadline is 1 hour; the default
poll interval is 15 seconds. Both values must be positive (bounded at 24 hours and 10 minutes
respectively). Individual HTTP requests are capped at 30 seconds. Exit `0` prints a JSON proof to
stdout. Invalid input exits `2`. Missing, failed, cancelled, or incomplete proof, API failure, or
timeout exits `1`, writes the refusal to stderr, and states that nothing was tagged.

The policy is fixed: `.github/workflows/ci.yml`, `main` branch, exact SHA and repository. The
workflow identity is resolved from the Actions API (`path == .github/workflows/ci.yml`), not
trusted by display name. The newest eligible run by run number (then run ID) wins; an older green
run never substitutes for a newer matching run. It verifies the latest run attempt and paginates the
jobs endpoint, requiring successful `check` and `packaging` jobs. If these job names change in
`ci.yml`, update `REQUIRED_JOBS` in `release_gate.py` and its tests with the workflow change.

Optional credentials are read only from `GH_TOKEN`, then `GITHUB_TOKEN`. Redirects are refused,
response bodies and credentials are never printed, and transient 429/5xx responses retry within the
overall deadline. Tests use an offline local HTTP server and require no network access or tokens.
