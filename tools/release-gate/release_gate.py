#!/usr/bin/env python3
"""Read-only pre-tag CI proof helper for exact-commit releases."""

from __future__ import annotations

import argparse
import json
import os
import re
import signal
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from typing import Any, Callable

WORKFLOW_FILE = "ci.yml"
WORKFLOW_PATH = f".github/workflows/{WORKFLOW_FILE}"
BRANCH = "main"
PUSH_EVENT = "push"
DISPATCH_EVENT = "workflow_dispatch"
DISPATCH_TITLE_PREFIX = "CI release "
REQUIRED_JOBS = ("check", "packaging")
DISPATCH_APPEAR_MAX = 300.0
REQUEST_TIMEOUT = 30.0
MAX_TIMEOUT = 24 * 3600.0
MAX_POLL = 600.0
PAGE_SIZE = 100
MAX_PAGES = 100

REPO_RE = re.compile(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")
SHA_RE = re.compile(r"^[0-9a-fA-F]{40}$")
DUR_PART_RE = re.compile(r"(\d+(?:\.\d+)?)(ms|s|m|h)")


class RedirectBlockedError(urllib.error.HTTPError):
    """Raised when an HTTP response attempts a redirect."""


class _NoRedirectHandler(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        raise RedirectBlockedError(
            req.full_url, code, "redirects are not allowed", headers, fp
        )


def parse_duration(raw: str) -> float:
    """Parse a Go-style positive duration string (e.g. '60m', '15s', '1h30m')."""
    text = raw.strip()
    if not text:
        raise ValueError("empty duration")
    pos = 0
    total = 0.0
    for match in DUR_PART_RE.finditer(text):
        if match.start() != pos:
            raise ValueError(f"invalid duration '{raw}'")
        value = float(match.group(1))
        unit = match.group(2)
        if unit == "ms":
            total += value / 1000.0
        elif unit == "s":
            total += value
        elif unit == "m":
            total += value * 60.0
        elif unit == "h":
            total += value * 3600.0
        pos = match.end()
    if pos != len(text) or total <= 0:
        raise ValueError(f"invalid duration '{raw}'")
    return total


class GateError(Exception):
    """Expected refusal when CI proof cannot be obtained."""


class GitHubGate:
    """Polls GitHub Actions for an exact-commit green CI proof."""

    def __init__(
        self,
        *,
        repo: str,
        sha: str,
        token: str,
        api_base: str = "https://api.github.com",
        timeout: float = 3600.0,
        poll_interval: float = 15.0,
        dispatch_on_missing: bool = False,
        now_fn: Callable[[], float] = time.monotonic,
        sleep_fn: Callable[[float], None] = time.sleep,
    ) -> None:
        self.repo = repo
        self.sha = sha.lower()
        self.token = token
        self.api_base = api_base.rstrip("/")
        self.timeout = timeout
        self.poll_interval = poll_interval
        self.dispatch_on_missing = dispatch_on_missing
        self.now = now_fn
        self.sleep = sleep_fn
        self.opener = urllib.request.build_opener(_NoRedirectHandler())
        self.deadline = self.now() + self.timeout

    def _request(
        self, method: str, path_and_query: str, body: dict[str, Any] | None = None
    ) -> tuple[int, Any]:
        url = f"{self.api_base}{path_and_query}"
        payload = json.dumps(body).encode("utf-8") if body is not None else None
        backoff = 1.0
        while True:
            remaining = self.deadline - self.now()
            if remaining <= 0:
                raise GateError("timed out waiting for GitHub Actions API")
            req = urllib.request.Request(url, data=payload, method=method)
            req.add_header("Accept", "application/vnd.github+json")
            req.add_header("X-GitHub-Api-Version", "2022-11-28")
            req.add_header("User-Agent", "sidescope-release-gate")
            if self.token:
                req.add_header("Authorization", f"Bearer {self.token}")
            if payload is not None:
                req.add_header("Content-Type", "application/json")
            try:
                with self.opener.open(
                    req, timeout=min(REQUEST_TIMEOUT, max(1.0, remaining))
                ) as resp:
                    raw = resp.read()
                    data = json.loads(raw.decode("utf-8")) if raw else None
                    return resp.status, data
            except RedirectBlockedError as exc:
                raise GateError(f"GitHub API redirect refused (HTTP {exc.code})") from exc
            except urllib.error.HTTPError as exc:
                if exc.code == 429 or 500 <= exc.code <= 599:
                    wait = min(backoff, max(0.0, self.deadline - self.now()))
                    if wait <= 0:
                        raise GateError(
                            f"GitHub API returned HTTP {exc.code} before deadline"
                        ) from exc
                    self.sleep(wait)
                    backoff = min(backoff * 2.0, 15.0)
                    continue
                raise GateError(
                    f"GitHub API {method} {path_and_query} failed with HTTP {exc.code}"
                ) from exc
            except (urllib.error.URLError, TimeoutError, OSError) as exc:
                wait = min(backoff, max(0.0, self.deadline - self.now()))
                if wait <= 0:
                    raise GateError(f"GitHub API transport error: {exc}") from exc
                self.sleep(wait)
                backoff = min(backoff * 2.0, 15.0)

    def _get_workflow(self) -> dict[str, Any]:
        _, wf = self._request(
            "GET", f"/repos/{self.repo}/actions/workflows/{WORKFLOW_FILE}"
        )
        if not isinstance(wf, dict) or not wf.get("id") or wf.get("path") != WORKFLOW_PATH:
            raise GateError(
                "the Actions workflow identity did not match the required CI workflow"
            )
        return wf

    def _list_runs(self, workflow_id: int) -> list[dict[str, Any]]:
        runs: list[dict[str, Any]] = []
        for page in range(1, MAX_PAGES + 1):
            query = urllib.parse.urlencode(
                {"branch": BRANCH, "per_page": PAGE_SIZE, "page": page}
            )
            _, data = self._request(
                "GET",
                f"/repos/{self.repo}/actions/workflows/{workflow_id}/runs?{query}",
            )
            page_runs = data.get("workflow_runs") or []
            runs.extend(page_runs)
            if len(page_runs) < PAGE_SIZE or len(runs) >= int(data.get("total_count") or 0):
                break
        return runs

    def _eligible(self, run: dict[str, Any], workflow_id: int) -> bool:
        if run.get("workflow_id") != workflow_id:
            return False
        if run.get("path") and run.get("path") != WORKFLOW_PATH:
            return False
        repo_name = (run.get("repository") or {}).get("full_name")
        if repo_name and repo_name != self.repo:
            return False
        if run.get("head_branch") != BRANCH:
            return False
        event = run.get("event")
        if event == PUSH_EVENT:
            return (run.get("head_sha") or "").lower() == self.sha
        if event == DISPATCH_EVENT:
            return run.get("display_title") == f"{DISPATCH_TITLE_PREFIX}{self.sha}"
        return False

    def _select_run(
        self, runs: list[dict[str, Any]], workflow_id: int, known_ids: set[int] | None
    ) -> dict[str, Any] | None:
        eligible = [r for r in runs if self._eligible(r, workflow_id)]
        if known_ids is not None:
            eligible = [r for r in eligible if int(r["id"]) not in known_ids]
        if not eligible:
            return None
        eligible.sort(
            key=lambda r: (int(r.get("run_number") or 0), int(r.get("id") or 0)),
            reverse=True,
        )
        return eligible[0]

    def _list_jobs(self, run_id: int, attempt: int) -> list[dict[str, Any]]:
        jobs: list[dict[str, Any]] = []
        for page in range(1, MAX_PAGES + 1):
            query = urllib.parse.urlencode({"per_page": PAGE_SIZE, "page": page})
            _, data = self._request(
                "GET",
                f"/repos/{self.repo}/actions/runs/{run_id}/attempts/{attempt}/jobs?{query}",
            )
            page_jobs = data.get("jobs") or []
            jobs.extend(page_jobs)
            if len(page_jobs) < PAGE_SIZE or len(jobs) >= int(data.get("total_count") or 0):
                break
        return jobs

    def _verify_jobs(self, run: dict[str, Any]) -> None:
        attempt = int(run.get("run_attempt") or 1)
        jobs = self._list_jobs(int(run["id"]), attempt)
        by_name = {j.get("name"): j for j in jobs if j.get("name")}
        missing_or_bad = []
        for name in REQUIRED_JOBS:
            job = by_name.get(name)
            if not job or job.get("conclusion") != "success":
                state = job.get("conclusion") if job else "missing"
                missing_or_bad.append(f"{name}={state}")
        if missing_or_bad:
            raise GateError(
                f"CI run {run['id']} did not pass required jobs ({', '.join(missing_or_bad)})"
            )

    def _dispatch_ci(self) -> None:
        self._request(
            "POST",
            f"/repos/{self.repo}/actions/workflows/{WORKFLOW_FILE}/dispatches",
            body={"ref": BRANCH, "inputs": {"sha": self.sha}},
        )

    def _manual_dispatch_hint(self) -> str:
        return (
            f"run `gh workflow run {WORKFLOW_FILE} --repo {self.repo} "
            f"--ref {BRANCH} -f sha={self.sha}`"
        )

    def wait(self) -> dict[str, Any]:
        self.deadline = self.now() + self.timeout
        wf = self._get_workflow()
        workflow_id = int(wf["id"])
        dispatched_at: float | None = None
        known_ids: set[int] | None = None

        while True:
            if self.now() >= self.deadline:
                raise GateError(f"timed out after {self.timeout:.0f}s waiting for CI proof")

            runs = self._list_runs(workflow_id)
            selected = self._select_run(runs, workflow_id, known_ids)

            if selected is None:
                if dispatched_at is not None:
                    if self.now() - dispatched_at > DISPATCH_APPEAR_MAX:
                        raise GateError(
                            "dispatched CI run did not appear within 5m; "
                            + self._manual_dispatch_hint()
                        )
                elif self.dispatch_on_missing:
                    known_ids = {int(r["id"]) for r in runs if r.get("id") is not None}
                    self._dispatch_ci()
                    dispatched_at = self.now()
                else:
                    raise GateError(
                        f"no CI run found for {self.sha}; " + self._manual_dispatch_hint()
                    )
            else:
                _, current = self._request(
                    "GET", f"/repos/{self.repo}/actions/runs/{selected['id']}"
                )
                if not self._eligible(current, workflow_id):
                    raise GateError("selected Actions run no longer proves the requested commit")
                status = current.get("status")
                conclusion = current.get("conclusion")
                if status == "completed":
                    if conclusion == "success":
                        self._verify_jobs(current)
                        return {
                            "repository": self.repo,
                            "sha": self.sha,
                            "workflow_id": workflow_id,
                            "workflow_path": WORKFLOW_PATH,
                            "branch": BRANCH,
                            "event": current.get("event"),
                            "run_id": current.get("id"),
                            "run_number": current.get("run_number"),
                            "run_attempt": current.get("run_attempt"),
                            "html_url": current.get("html_url"),
                            "conclusion": conclusion,
                        }
                    if (
                        conclusion == "cancelled"
                        and current.get("event") == PUSH_EVENT
                        and self.dispatch_on_missing
                        and dispatched_at is None
                    ):
                        known_ids = {int(r["id"]) for r in runs if r.get("id") is not None}
                        self._dispatch_ci()
                        dispatched_at = self.now()
                    else:
                        raise GateError(
                            f"CI run {current.get('id')} concluded '{conclusion}'; "
                            + self._manual_dispatch_hint()
                        )

            remaining = self.deadline - self.now()
            if remaining <= 0:
                raise GateError("timed out waiting for CI proof")
            self.sleep(min(self.poll_interval, remaining))


def main(argv: list[str] | None = None) -> int:
    signal.signal(signal.SIGINT, signal.default_int_handler)
    parser = argparse.ArgumentParser(
        prog="release-gate",
        description="Wait for an exact-commit green CI proof on main.",
    )
    parser.add_argument("--repo", required=True, help="OWNER/REPO")
    parser.add_argument("--sha", required=True, help="Full 40-char commit SHA")
    parser.add_argument("--timeout", default="1h", help="Total wait deadline (default 1h)")
    parser.add_argument(
        "--poll-interval", default="15s", help="Poll interval (default 15s)"
    )
    parser.add_argument(
        "--dispatch-on-missing",
        action="store_true",
        help="Dispatch ci.yml on main if no eligible run exists or push run was cancelled",
    )
    parser.add_argument(
        "--api-base",
        default="https://api.github.com",
        help="GitHub API base URL",
    )

    try:
        args = parser.parse_args(argv)
        if (
            not REPO_RE.match(args.repo)
            or ".." in args.repo
            or not SHA_RE.match(args.sha)
        ):
            raise ValueError("invalid --repo or --sha")
        timeout = parse_duration(args.timeout)
        poll_interval = parse_duration(args.poll_interval)
        if timeout <= 0 or timeout > MAX_TIMEOUT or poll_interval <= 0 or poll_interval > MAX_POLL:
            raise ValueError("durations out of allowed bounds")
    except SystemExit as exc:
        return int(exc.code or 0)
    except ValueError as exc:
        print(f"release-gate: invalid arguments: {exc}", file=sys.stderr)
        return 2

    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN") or ""
    gate = GitHubGate(
        repo=args.repo,
        sha=args.sha,
        token=token,
        api_base=args.api_base,
        timeout=timeout,
        poll_interval=poll_interval,
        dispatch_on_missing=args.dispatch_on_missing,
    )
    print(
        f"Waiting for {WORKFLOW_PATH} CI proof at {gate.sha} (timeout {args.timeout})",
        file=sys.stderr,
    )
    try:
        proof = gate.wait()
    except GateError as exc:
        print(
            f"release-gate: CI proof unavailable: {exc}. Nothing was tagged; "
            "rerun the release request after resolving CI or API access.",
            file=sys.stderr,
        )
        return 1
    except KeyboardInterrupt:
        print("release-gate: interrupted. Nothing was tagged.", file=sys.stderr)
        return 1

    print(json.dumps(proof, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
