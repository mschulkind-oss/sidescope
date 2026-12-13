"""Offline tests for tools/release-gate/release_gate.py."""

from __future__ import annotations

import io
import json
import sys
import threading
import unittest
from contextlib import redirect_stderr, redirect_stdout
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_gate  # noqa: E402

SHA = "a" * 40
REPO = "mschulkind-oss/sidescope"


class FakeGitHubState:
    def __init__(self) -> None:
        self.workflow: dict[str, Any] = {
            "id": 101,
            "path": ".github/workflows/ci.yml",
        }
        self.runs: list[dict[str, Any]] = []
        self.jobs_by_run: dict[int, list[dict[str, Any]]] = {}
        self.dispatches: list[dict[str, Any]] = []
        self.on_get_run: Any = None


def make_handler(state: FakeGitHubState):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args: Any) -> None:  # noqa: A002
            return

        def _send_json(self, code: int, payload: Any) -> None:
            body = json.dumps(payload).encode("utf-8") if payload is not None else b""
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            if body:
                self.wfile.write(body)

        def do_GET(self) -> None:  # noqa: N802
            path = self.path.split("?", 1)[0]
            if path == f"/repos/{REPO}/actions/workflows/ci.yml":
                self._send_json(200, state.workflow)
                return
            if path == f"/repos/{REPO}/actions/workflows/{state.workflow['id']}/runs":
                self._send_json(
                    200, {"total_count": len(state.runs), "workflow_runs": state.runs}
                )
                return
            prefix = f"/repos/{REPO}/actions/runs/"
            if path.startswith(prefix):
                rest = path[len(prefix) :]
                parts = rest.split("/")
                run_id = int(parts[0])
                if len(parts) == 1:
                    if state.on_get_run:
                        state.on_get_run(run_id)
                    for r in state.runs:
                        if r["id"] == run_id:
                            self._send_json(200, r)
                            return
                    self._send_json(404, {"message": "not found"})
                    return
                if len(parts) == 4 and parts[1] == "attempts" and parts[3] == "jobs":
                    jobs = state.jobs_by_run.get(run_id, [])
                    self._send_json(200, {"total_count": len(jobs), "jobs": jobs})
                    return
            self._send_json(404, {"message": f"unhandled {path}"})

        def do_POST(self) -> None:  # noqa: N802
            path = self.path.split("?", 1)[0]
            if path == f"/repos/{REPO}/actions/workflows/ci.yml/dispatches":
                length = int(self.headers.get("Content-Length", "0"))
                raw = self.rfile.read(length) if length else b"{}"
                payload = json.loads(raw.decode("utf-8"))
                state.dispatches.append(payload)
                new_id = 900 + len(state.dispatches)
                state.runs.append(
                    {
                        "id": new_id,
                        "run_number": 50 + len(state.dispatches),
                        "run_attempt": 1,
                        "workflow_id": state.workflow["id"],
                        "path": ".github/workflows/ci.yml",
                        "head_sha": "b" * 40,
                        "head_branch": "main",
                        "event": "workflow_dispatch",
                        "status": "completed",
                        "conclusion": "success",
                        "display_title": f"CI release {payload['inputs']['sha']}",
                        "html_url": f"https://github.com/{REPO}/actions/runs/{new_id}",
                        "repository": {"full_name": REPO},
                    }
                )
                state.jobs_by_run[new_id] = [
                    {"name": "check", "conclusion": "success"},
                    {"name": "packaging", "conclusion": "success"},
                ]
                self._send_json(204, None)
                return
            self._send_json(404, {"message": f"unhandled {path}"})

    return Handler


class ReleaseGateTests(unittest.TestCase):
    def setUp(self) -> None:
        self.state = FakeGitHubState()
        self.server = ThreadingHTTPServer(("127.0.0.1", 0), make_handler(self.state))
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()
        self.api_base = f"http://127.0.0.1:{self.server.server_address[1]}"

    def tearDown(self) -> None:
        self.server.shutdown()
        self.server.server_close()

    def _run_cli(self, *extra: str) -> tuple[int, str, str]:
        out = io.StringIO()
        err = io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = release_gate.main(
                [
                    "--repo",
                    REPO,
                    "--sha",
                    SHA,
                    "--api-base",
                    self.api_base,
                    "--timeout",
                    "5s",
                    "--poll-interval",
                    "10ms",
                    *extra,
                ]
            )
        return code, out.getvalue(), err.getvalue()

    def test_green_push_run(self) -> None:
        self.state.runs.append(
            {
                "id": 10,
                "run_number": 10,
                "run_attempt": 1,
                "workflow_id": 101,
                "path": ".github/workflows/ci.yml",
                "head_sha": SHA,
                "head_branch": "main",
                "event": "push",
                "status": "completed",
                "conclusion": "success",
                "html_url": f"https://github.com/{REPO}/actions/runs/10",
                "repository": {"full_name": REPO},
            }
        )
        self.state.jobs_by_run[10] = [
            {"name": "check", "conclusion": "success"},
            {"name": "packaging", "conclusion": "success"},
        ]
        code, out, _ = self._run_cli()
        self.assertEqual(code, 0)
        proof = json.loads(out)
        self.assertEqual(proof["run_id"], 10)
        self.assertEqual(proof["conclusion"], "success")

    def test_queued_then_green_run(self) -> None:
        run = {
            "id": 11,
            "run_number": 11,
            "run_attempt": 1,
            "workflow_id": 101,
            "path": ".github/workflows/ci.yml",
            "head_sha": SHA,
            "head_branch": "main",
            "event": "push",
            "status": "in_progress",
            "conclusion": None,
            "html_url": f"https://github.com/{REPO}/actions/runs/11",
            "repository": {"full_name": REPO},
        }
        self.state.runs.append(run)
        self.state.jobs_by_run[11] = [
            {"name": "check", "conclusion": "success"},
            {"name": "packaging", "conclusion": "success"},
        ]
        calls = 0

        def advance(_run_id: int) -> None:
            nonlocal calls
            calls += 1
            if calls >= 2:
                run["status"] = "completed"
                run["conclusion"] = "success"

        self.state.on_get_run = advance
        code, out, _ = self._run_cli()
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(out)["run_id"], 11)

    def test_failed_push_run_refused_without_dispatch(self) -> None:
        self.state.runs.append(
            {
                "id": 12,
                "run_number": 12,
                "run_attempt": 1,
                "workflow_id": 101,
                "path": ".github/workflows/ci.yml",
                "head_sha": SHA,
                "head_branch": "main",
                "event": "push",
                "status": "completed",
                "conclusion": "failure",
                "html_url": f"https://github.com/{REPO}/actions/runs/12",
                "repository": {"full_name": REPO},
            }
        )
        code, _, err = self._run_cli("--dispatch-on-missing")
        self.assertEqual(code, 1)
        self.assertEqual(self.state.dispatches, [])
        self.assertIn("Nothing was tagged", err)

    def test_cancelled_push_run_and_dispatch_on_missing(self) -> None:
        self.state.runs.append(
            {
                "id": 13,
                "run_number": 13,
                "run_attempt": 1,
                "workflow_id": 101,
                "path": ".github/workflows/ci.yml",
                "head_sha": SHA,
                "head_branch": "main",
                "event": "push",
                "status": "completed",
                "conclusion": "cancelled",
                "html_url": f"https://github.com/{REPO}/actions/runs/13",
                "repository": {"full_name": REPO},
            }
        )
        code, _, _ = self._run_cli()
        self.assertEqual(code, 1)
        self.assertEqual(self.state.dispatches, [])

        code, out, _ = self._run_cli("--dispatch-on-missing")
        self.assertEqual(code, 0)
        self.assertEqual(len(self.state.dispatches), 1)
        self.assertEqual(json.loads(out)["event"], "workflow_dispatch")

    def test_missing_or_failed_packaging_job_refused(self) -> None:
        self.state.runs.append(
            {
                "id": 14,
                "run_number": 14,
                "run_attempt": 1,
                "workflow_id": 101,
                "path": ".github/workflows/ci.yml",
                "head_sha": SHA,
                "head_branch": "main",
                "event": "push",
                "status": "completed",
                "conclusion": "success",
                "html_url": f"https://github.com/{REPO}/actions/runs/14",
                "repository": {"full_name": REPO},
            }
        )
        self.state.jobs_by_run[14] = [
            {"name": "check", "conclusion": "success"},
            {"name": "packaging", "conclusion": "failure"},
        ]
        code, _, err = self._run_cli()
        self.assertEqual(code, 1)
        self.assertIn("packaging=failure", err)

    def test_workflow_path_mismatch_refused(self) -> None:
        self.state.workflow["path"] = ".github/workflows/other.yml"
        code, _, err = self._run_cli()
        self.assertEqual(code, 1)
        self.assertIn("workflow identity", err)

    def test_invalid_args_exit_2(self) -> None:
        out = io.StringIO()
        err = io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = release_gate.main(["--repo", "bad", "--sha", "short"])
        self.assertEqual(code, 2)


if __name__ == "__main__":
    unittest.main()
