#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Aerobag contributors
# SPDX-License-Identifier: AGPL-3.0-or-later

"""Read first-attempt GitHub Actions outcomes; reruns never overwrite the original red.

Requires authenticated gh. This is a read-only collector, not a retry tool.
Annotations record investigation conclusions separately from observed outcomes.
"""
from __future__ import annotations

import argparse
from datetime import date, datetime, timezone
import json
from pathlib import Path
import subprocess
from urllib.parse import urlencode


DISPOSITIONS = {"fix", "mitigation", "diagnostics", "recovery", "unresolved"}
CONFIDENCES = {"demonstrated", "supported", "unknown"}


def api(path: str, *, pages: bool = False):
    command = ["gh", "api", path]
    if pages:
        command.append("--paginate")
    output = subprocess.check_output(command, text=True, timeout=90)
    if not pages:
        return json.loads(output)
    # gh --paginate emits one JSON document per response (including older gh
    # releases without --slurp). Decode that stream without dropping any page.
    decoder = json.JSONDecoder()
    result = []
    while output.strip():
        value, end = decoder.raw_decode(output.lstrip())
        result.append(value)
        output = output.lstrip()[end:]
    return result


def summarize(runs: list[dict]) -> dict:
    terminal = [run for run in runs if run["first_attempt"]["conclusion"] in {"success", "failure", "timed_out", "action_required"}]
    reds = [run for run in terminal if run["first_attempt"]["conclusion"] != "success"]
    families: dict[str, int] = {}
    for run in reds:
        family = run.get("investigation", {}).get("family", "unclassified")
        families[family] = families.get(family, 0) + 1
    return {
        "runs_observed": len(runs), "terminal_first_attempts": len(terminal),
        "first_attempt_reds": len(reds),
        "first_attempt_red_fraction": len(reds) / len(terminal) if terminal else None,
        "recovered_after_rerun": sum(run["latest"]["conclusion"] == "success" for run in reds),
        "canceled_first_attempts": sum(run["first_attempt"]["conclusion"] == "cancelled" for run in runs),
        "pending_first_attempts": sum(run["first_attempt"]["conclusion"] is None for run in runs),
        "red_families": families,
    }


def collect(repo: str, since: str, until: str, annotations: dict, fetch=api) -> dict:
    # Query complete days, with API pagination. Use UTC dates as GitHub does.
    query = urlencode({"created": f"{since}..{until}", "per_page": 100})
    pages = fetch(f"repos/{repo}/actions/runs?{query}", pages=True)
    if sum(len(page["workflow_runs"]) for page in pages) >= 1000:
        raise ValueError("GitHub caps filtered run searches at 1000; choose a shorter window")
    records = []
    for run in [run for page in pages for run in page["workflow_runs"]]:
        prefix = f"repos/{repo}/actions/runs/{run['id']}"
        first = fetch(f"{prefix}/attempts/1") if run["run_attempt"] > 1 else run
        failed_jobs = []
        if first["conclusion"] not in {"success", "cancelled", None}:
            jobs = fetch(f"{prefix}/attempts/1/jobs?per_page=100", pages=True)
            for job in [job for page in jobs for job in page["jobs"]]:
                if job["conclusion"] not in {"success", "skipped", "cancelled", None}:
                    failed_jobs.append({
                        "id": job["id"], "name": job["name"], "url": job["html_url"],
                        "conclusion": job["conclusion"],
                        "failed_steps": [step["name"] for step in job.get("steps", [])
                                         if step["conclusion"] in {"failure", "timed_out"}],
                    })
        record = {
            "run_id": run["id"], "workflow": run["name"], "event": run["event"],
            "created_at": run["created_at"], "url": run["html_url"],
            # Server head is not necessarily the retained client being tested.
            "identities": {"workflow_head": run["head_sha"], "client": None,
                           "harness": None, "fixture": None, "runtime": None},
            "first_attempt": {"conclusion": first["conclusion"], "failed_jobs": failed_jobs},
            "latest": {"attempt": run["run_attempt"], "conclusion": run["conclusion"]},
        }
        investigation = annotations.get(str(run["id"]))
        if investigation is not None:
            if investigation.get("disposition") not in DISPOSITIONS or investigation.get("confidence") not in CONFIDENCES:
                raise ValueError(f"invalid investigation classification for run {run['id']}")
            if not investigation.get("family") or not investigation.get("evidence"):
                raise ValueError(f"investigation requires family and evidence for run {run['id']}")
            record["investigation"] = investigation
        records.append(record)
    records.sort(key=lambda run: (run["created_at"], run["run_id"]))
    return {"schema_version": 1, "repo": repo, "collected_at": datetime.now(timezone.utc).isoformat(),
            "utc_window": {"since": since, "until": until},
            "summary": summarize(records), "runs": records}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", default="aerobag/aerobag")
    parser.add_argument("--since", required=True, type=date.fromisoformat)
    parser.add_argument("--until", required=True, type=date.fromisoformat)
    parser.add_argument("--annotations", type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    if args.until < args.since:
        parser.error("until precedes since")
    annotations = json.loads(args.annotations.read_text()) if args.annotations else {}
    result = collect(args.repo, args.since.isoformat(), args.until.isoformat(), annotations)
    args.output.write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result["summary"], indent=2))


if __name__ == "__main__":
    main()
