#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Aerobag contributors
# SPDX-License-Identifier: AGPL-3.0-or-later

"""Publish one-run-ahead warnings from first-attempt Android journey timings."""
from __future__ import annotations

import argparse
from collections import defaultdict
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
from statistics import median
from zipfile import ZipFile


HISTORY = 90  # outcomes, plus the run that made the earliest prediction
ARTIFACT = "android-timing-v1"


def read_shard(lane: str, job_id: int, conclusion: str, archive: ZipFile | None) -> dict:
    """Read only per-journey results. The suite also copies its failure to the root."""
    root = PurePosixPath(f"test-results/release-journey-android-{lane}")
    samples = defaultdict(list)
    shard = dict(job_id=job_id, conclusion=conclusion, graphics=None, emulator=None,
                 journeys=0, transitions=0, controls={}, deadlines={}, unidentified_deadlines=0)
    if archive is None:
        return shard
    for filename in archive.namelist():
        path = PurePosixPath(filename)
        if path.name == "emulator.log" and path.parts[0] == ".ci":
            log = archive.read(filename).decode(errors="replace")
            for key, label in (("graphics", "Graphics Adapter"), ("emulator", "Android emulator version")):
                match = re.search(rf"\| {label} (?!Vendor )([^\r\n]+)", log)
                if match:
                    shard[key] = match[1].strip()
        if path.name != "result.json" or path.parent.parent != root:
            continue
        result = json.loads(archive.read(filename))
        if result["platform"] != "android" or result["id"] != path.parent.name:
            raise ValueError(f"Unexpected journey identity in {filename}")
        if conclusion == "success" and result["status"] != "pass":
            raise ValueError(f"Failed journey in successful job {job_id}")
        shard["journeys"] += 1
        for t in result["diagnostics"].get("user_transitions", []):
            shard["transitions"] += 1
            ready = t["ready_state"]
            key = ready.get("test_id") if isinstance(ready, dict) else None
            if key is not None and not isinstance(key, str):
                raise ValueError(f"Invalid control ID in {filename}")
            response = t["response_ms"]
            # A readiness timeout, rejected input or other early failure is a
            # different outcome. Require the recorded response budget to expire.
            if t["outcome"] == "fail":
                if (t["failure_phase"] in ("action", "completion") and response is not None
                        and response >= t["response_budget_ms"]):
                    if key:
                        shard["deadlines"][key] = dict(journey=result["id"], phase=t["failure_phase"],
                                                       response_ms=response, budget_ms=t["response_budget_ms"])
                    else:
                        shard["unidentified_deadlines"] += 1
                continue
            action = t.get("action_result")
            if (conclusion == "success" and t["outcome"] == "pass" and key
                    and not (isinstance(action, dict) and action.get("skipped"))):
                samples[key].append(t)

    # The same control can appear in several journeys. A failed shard may
    # have stopped before the slowest one. Never score its other controls clean.
    for key, rows in samples.items():
        shard["controls"][key] = {
            "n": len(rows),
            "delta_ms": median(t["response_ms"] - t["response_target_ms"] for t in rows),
            **{field: median(t[field] for t in rows)
               for field in ("response_ms", "action_ms", "completion_ms")},
        }
    return shard


def controls(run: dict):
    for lane, shard in run["shards"].items():
        for key, record in shard["controls"].items():
            yield lane, key, record


def score(runs: list[dict]) -> dict:
    def counts():
        return dict(deadline=0, passed=0, unscored=0)

    scores = dict(warned=counts(), quiet=counts(), no_forecast=0, events=[])
    # Score only the decisions actually issued in the previous report.
    for i in range(max(0, len(runs) - HISTORY), len(runs)):
        actual = runs[i]
        previous = runs[i - 1] if i else {"id": None, "shards": {}}

        def record(lane, key, outcome):
            origin = None if outcome == "no forecast" else previous["id"]
            scores["events"].append(dict(lane=lane, control=key, forecast=origin,
                                         actual=actual["id"], outcome=outcome))

        predictions = {(lane, key): row["warning"] for lane, key, row in controls(previous)
                       if row["warning"] is not None}
        for (lane, key), warned in predictions.items():
            shard = actual["shards"].get(lane, {})
            cohort = scores["warned" if warned else "quiet"]
            if key in shard.get("deadlines", {}):
                cohort["deadline"] += 1
                record(lane, key, "hit" if warned else "miss")
            elif key in shard.get("controls", {}):
                cohort["passed"] += 1
                if warned:
                    record(lane, key, "false alarm")
            else:
                cohort["unscored"] += 1
                if warned:
                    record(lane, key, "unscored")
        for lane, shard in actual["shards"].items():
            scores["no_forecast"] += shard["unidentified_deadlines"]
            for key in shard["deadlines"]:
                if (lane, key) not in predictions:
                    scores["no_forecast"] += 1
                    record(lane, key, "no forecast")
    return scores


def window(runs, lane, key):
    return [run["shards"].get(lane, {}).get("controls", {}).get(key) for run in runs[-3:]]


def build_report(repo: str, history: list[dict], current: dict) -> dict:
    runs = [*history[-HISTORY:], current]
    for lane, key, row in controls(current):
        last = window(runs, lane, key)
        row["warning"] = (all(item["delta_ms"] > 0 for item in last)
                          if len(last) == 3 and all(last) else None)
    return dict(schema_version=1, repository=repo, runs=runs, score=score(runs))


def render(report: dict) -> str:
    history, scores = report["runs"], report["score"]
    current = history[-1]
    by_id = {run["id"]: run for run in history}

    def link(run, lane):
        if not run:
            return "—"
        url = f"https://github.com/{report['repository']}/actions/runs/{run['id']}"
        job = run["shards"].get(lane)
        if job:
            url += f"/job/{job['job_id']}"
        return f"[#{run['run_number']}]({url})"

    def code(text):
        return "`" + " ".join(text.split()).replace("`", "'").replace("|", "¦")[:100] + "`"

    rows = sorted(controls(current), key=lambda item: (-item[2]["delta_ms"], item[0], item[1]))
    warnings = [item for item in rows if item[2]["warning"]]
    eligible = sum(row["warning"] is not None for _, _, row in rows)
    shards = current["shards"]
    complete = sum(s["conclusion"] == "success" and s["journeys"] > 0 for s in shards.values())
    missing = sorted(lane for lane, s in shards.items() if not s["journeys"])
    heading = "Timing data unavailable"
    if eligible:
        noun = "warning" if len(warnings) == 1 else "warnings"
        heading = f"{len(warnings)} {noun} for the next E2E main run"
    elif rows:
        previous = {(lane, key) for lane, key, _ in controls(history[-2])} if len(history) > 1 else set()
        streak = 2 if any((lane, key) in previous for lane, key, _ in rows) else 1
        heading = f"Collecting history · longest streak {streak} of 3 runs"
    lines = [
        "## Android timing advisory", "",
        f"**{heading}** · {eligible} of {len(rows)} control and shard pairs have three observations "
        f"· {complete} of {len(shards)} shards supplied a full run.",
        "",
        "For each control in a shard, we take the median of response time minus target. "
        "Three consecutive first attempts above zero trigger a warning for the next run.",
    ]
    if missing:
        lines += ["", f"Timing data unavailable for {', '.join(missing)}."]
    if any(not r["shards"] for r in history[-3:-1]):
        lines += ["", "A missing report interrupted the three-run window."]
    if rows:
        title = "Warnings" if warnings else "Largest median differences this run"
        if len(warnings) > 12:
            title += " (first 12 shown)"
        lines += ["", f"### {title}", "",
                  "| Shard | Control | Latest samples | Median response | Median vs target in ms, oldest first |",
                  "| --- | --- | ---: | ---: | ---: |"]
        for lane, key, row in warnings[:12] or rows[:3]:
            deltas = " → ".join(f"{r['delta_ms']:+g}" if r else "—" for r in window(history, lane, key))
            lines.append(f"| {lane} {link(current, lane)} | {code(key)} | {row['n']} "
                         f"| {row['response_ms']:g} ms | {deltas} |")
    lines += ["", f"### Forecast results through run #{current['run_number']}", "",
              "| Previous prediction | Deadline failures | Passed | Unscored | Failure rate |",
              "| --- | ---: | ---: | ---: | ---: |"]
    for label, cohort in (("Warned", scores["warned"]), ("No warning", scores["quiet"])):
        count = cohort["deadline"] + cohort["passed"]
        rate = f"{100 * cohort['deadline'] / count:.2f}%" if count else "No data"
        lines.append(f"| {label} | {cohort['deadline']} | {cohort['passed']} | {cohort['unscored']} | {rate} |")
    hits, misses = scores["warned"]["deadline"], scores["quiet"]["deadline"]
    coverage = (f"Warnings caught **{hits} of {hits + misses}** forecastable deadline failures."
                if hits + misses else "No forecastable deadline failures yet.")
    if n := scores["no_forecast"]:
        coverage += f" {n} deadline failure{'s' if n != 1 else ''} had no forecast."
    lines += ["", coverage,
              "Only the next main push or scheduled run counts. A missing control or interrupted shard "
              "leaves a prediction unscored unless that control hit its action or completion deadline."]
    if scores["events"]:
        lines += ["", "| Recent outcome | Shard | Control | Prediction | Result |",
                  "| --- | --- | --- | --- | --- |"]
        for event in reversed(scores["events"][-10:]):
            lane = event["lane"]
            origin = link(by_id.get(event["forecast"]), None)
            outcome = link(by_id[event["actual"]], lane)
            lines.append(f"| {event['outcome']} | {lane} | {code(event['control'])} | {origin} | {outcome} |")
    graphics = sorted({code(s["graphics"]) for s in shards.values() if s["graphics"]})
    lines += ["", f"Run {link(current, None)} · {current['created_at'][:10]} · {code(current['head_sha'][:10])} · "
              + (" · ".join(graphics) or "Graphics adapter unavailable"), "",
              f"`{ARTIFACT}/report.json` includes all control measurements and up to {HISTORY} runs of outcomes.", ""]
    return "\n".join(lines)


def github(path: str):
    data = subprocess.check_output(["gh", "api", path], timeout=15)
    return data if path.endswith("/zip") else json.loads(data)


def collect(repo: str, run_id: int, fetch=github) -> dict:
    """Read one current run and at most one previous report, never raw historical timings."""
    base = f"repos/{repo}/actions"

    def download(artifact):
        data = fetch(f"{base}/artifacts/{artifact['id']}/zip")
        if artifact["digest"] != "sha256:" + hashlib.sha256(data).hexdigest():
            raise ValueError(f"Incorrect digest for {artifact['name']}")
        return ZipFile(io.BytesIO(data))

    def metadata(run):
        return {field: run[field] for field in ("id", "run_number", "event", "head_sha", "created_at")}

    # Only a report from an earlier push or schedule of this workflow on
    # main is eligible. A PR can publish a same-named artifact.
    page = fetch(f"{base}/workflows/e2e-ci.yml/runs?branch=main&per_page=100")
    runs = sorted((r for r in page["workflow_runs"] if r["head_branch"] == "main"
                   and r["event"] in ("push", "schedule")), key=lambda r: r["run_number"])
    current = next((r for r in runs if r["id"] == run_id), None)
    if not current or current["run_attempt"] != 1:
        raise ValueError("Expected a first attempt on main")
    artifacts = fetch(f"{base}/artifacts?name={ARTIFACT}&per_page=100")["artifacts"]
    reports = {a["workflow_run"]["id"]: a for a in artifacts
               if a["name"] == ARTIFACT and not a["expired"] and a["created_at"] <= current["created_at"]}
    earlier = [r for r in runs if r["run_number"] < current["run_number"]]
    history = []
    for index, prior in reversed(list(enumerate(earlier))):
        if prior["id"] not in reports:
            continue
        with download(reports[prior["id"]]) as z:
            last = json.loads(z.read("report.json"))
        if (last["schema_version"] != 1 or last["repository"] != repo
                or metadata(last["runs"][-1]) != metadata(prior)):
            raise ValueError("Unexpected timing history identity")
        history = last["runs"]
        # Preserve cancellations and unavailable reports as gaps. A retry
        # of an old run cannot substitute fresh evidence for its first attempt.
        history.extend(dict(**metadata(r), shards={}) for r in earlier[index + 1:])
        break

    prefix = f"{base}/runs/{run_id}"
    jobs = fetch(f"{prefix}/attempts/1/jobs?per_page=100")["jobs"]
    files = {a["name"]: a for a in fetch(f"{prefix}/artifacts?per_page=100")["artifacts"]}
    shards = {}
    for job in jobs:
        match = re.fullmatch(r"release journeys / android / (s[0-9]+)", job["name"])
        if not match:
            continue
        lane = match[1]
        if job["run_attempt"] != 1 or job["head_sha"] != current["head_sha"] or lane in shards:
            raise ValueError("Unexpected Android job identity")
        artifact = files.get(f"release-journey-android-{lane}-results")
        if artifact:
            with download(artifact) as z:
                shards[lane] = read_shard(lane, job["id"], job["conclusion"], z)
        else:
            shards[lane] = read_shard(lane, job["id"], job["conclusion"], None)
    return build_report(repo, history, dict(**metadata(current), shards=shards))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    report = collect(os.environ["GITHUB_REPOSITORY"], int(os.environ["GITHUB_RUN_ID"]))
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "report.json").write_text(json.dumps(report, allow_nan=False) + "\n")
    (args.output / "summary.md").write_text(render(report))


if __name__ == "__main__":
    main()
