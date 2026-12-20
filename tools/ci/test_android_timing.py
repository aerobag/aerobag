# SPDX-FileCopyrightText: 2026 Aerobag contributors
# SPDX-License-Identifier: AGPL-3.0-or-later

import hashlib
import io
import json
from zipfile import ZipFile

import pytest

import android_timing as timing


def archive(files):
    buf = io.BytesIO()
    with ZipFile(buf, "w") as zipfile:
        for name, data in files.items():
            zipfile.writestr(name, data if isinstance(data, str) else json.dumps(data))
    return buf.getvalue()


def step(key="layers", ms=3200, *, phase=None, target=3000):
    return dict(description="open choices", ready_state={"test_id": key, "text": "never retain me"},
                response_ms=ms, response_target_ms=target, response_budget_ms=6000,
                action_ms=90, completion_ms=ms-90, ready_ms=19000,
                failure_phase=phase, outcome="fail" if phase else "pass")


def results(steps, lane="s2"):
    root = f"test-results/release-journey-android-{lane}"
    result = dict(id="shared.example", platform="android",
                  status="fail" if any(t["outcome"] == "fail" for t in steps) else "pass",
                  diagnostics={"user_transitions": steps})
    # A failure also produces a suite-level copy. In older runs it lacks timings.
    return archive({
        f"{root}/shared.example/result.json": result,
        f"{root}/result.json": {**result, "diagnostics": {}},
        ".ci/ui-target/android/emulator-stack-5900/emulator.log":
            "INFO | Graphics Adapter Vendor Google\nINFO | Graphics Adapter Direct GLES\n",
    })


def metadata(i):
    return dict(id=100+i, run_number=i, event="schedule", head_sha=f"{i:040x}",
                created_at=f"2026-12-{i:02d}T12:00:00Z")


def sample(i, steps, lane="s2", conclusion="success"):
    with ZipFile(io.BytesIO(results(steps, lane))) as z:
        return {**metadata(i), "shards": {lane: timing.read_shard(lane, i+900, conclusion, z)}}


def series(*runs):
    history = []
    for run in runs:
        report = timing.build_report("a/b", history, run)
        history = report["runs"]
    return report


def test_control_and_target_not_description_delay_or_sample_count():
    first = sample(1, [step()] * 6)
    # Median of the per-event excesses is +50, despite the different targets.
    second = sample(2, [step(ms=2900), {**step(ms=1200, target=1000), "description": "different"}])
    third = sample(3, [step(ms=3100), step(ms=3200), step(ms=1000),
                       {**step(ms=0), "action_result": {"skipped": "already-complete"}},
                       {**step(), "ready_state": "no control id"}])
    report = series(first, second, third)
    lanes = [run["shards"]["s2"] for run in report["runs"]]
    records = [lane["controls"]["layers"] for lane in lanes]
    assert [x["warning"] for x in records] == [None, None, True]
    assert [x["delta_ms"] for x in records] == [200, 50, 100]
    assert records[2]["n"] == 3
    assert lanes[2]["graphics"] == "Direct GLES"
    assert "never retain me" not in json.dumps(report)
    assert report["score"]["events"] == []  # A fresh warning has no outcome yet.
    summary = timing.render(report)
    assert "layers" in summary and "Direct GLES" in summary and "No data" in summary
    assert "https://github.com/a/b/actions/runs/103/job/903" in summary


def test_score_next_attempt_only_and_separate_warnings_from_base_rate():
    def votes(i):
        return sample(i, [step(), step("chart"), step("home", 3000), step("gone")])

    report = series(votes(1), votes(2), votes(3),
                    sample(4, [step(), step("chart", 2000), step("home", 1000)]),
                    sample(5, [step(ms=6060, phase="completion")], conclusion="failure"))
    score = report["score"]
    assert score["warned"] == {"deadline": 1, "passed": 2, "unscored": 1}
    assert score["quiet"] == {"deadline": 0, "passed": 1, "unscored": 2}
    assert score["no_forecast"] == 0
    assert [(e["forecast"], e["actual"]) for e in score["events"] if e["outcome"] == "hit"] == [(104, 105)]
    summary = timing.render(report)
    # The original prediction lives on the run summary, the outcome on the job.
    assert "[#4](https://github.com/a/b/actions/runs/104) | [#5](https://github.com/a/b/actions/runs/105/job/905)" in summary
    assert "| Warned | 1 | 2 | 1 | 33.33% |" in summary
    assert "| No warning | 0 | 1 | 2 | 0.00% |" in summary
    assert "1 of 1" in summary
    # Every other control in the interrupted shard is unknown, even if sampled.
    assert report["runs"][-1]["shards"]["s2"]["controls"] == {}


def test_a_quiet_control_can_miss_and_a_new_control_is_unscored():
    report = series(sample(1, [step()]), sample(2, [step(ms=3000)]), sample(3, [step()]),
                    sample(4, [step(ms=6000, phase="action")], conclusion="failure"),
                    sample(5, [step("new", 6050, phase="completion")], conclusion="failure"))
    assert report["score"]["quiet"]["deadline"] == 1
    assert report["score"]["no_forecast"] == 1
    assert [x["outcome"] for x in report["score"]["events"]] == ["miss", "no forecast"]
    assert "miss" in timing.render(report)
    assert "1 deadline failure had no forecast" in timing.render(report)


@pytest.mark.parametrize("middle", [
    sample(3, [step()], "s3"), sample(3, [step("other")]), {**metadata(3), "shards": {}},
    sample(3, [step()], conclusion="failure"),
])
def test_wrong_shard_absence_or_incomplete_run_breaks_streak(middle):
    report = series(sample(1, [step()]), sample(2, [step()]), middle, sample(4, [step()]))
    assert report["runs"][-1]["shards"]["s2"]["controls"]["layers"]["warning"] is None


def test_handling_early_errors_unidentified_deadlines_and_partial_shards():
    failed = sample(4, [step(), step("early", 200, phase="action"),
                        step("before", 9000, phase="ready"), step(None, 6100, phase="completion")],
                    conclusion="failure")
    report = series(*(sample(i, [step()]) for i in (1, 2, 3)), failed)
    assert report["score"]["warned"] == {"deadline": 0, "passed": 0, "unscored": 1}
    assert report["score"]["no_forecast"] == 1
    assert failed["shards"]["s2"]["deadlines"] == {}


def test_rolling_window_keeps_issued_forecasts_and_never_invents_a_hit(monkeypatch):
    monkeypatch.setattr(timing, "HISTORY", 3)
    report = series(*(sample(i, [step()]) for i in range(1, 8)))
    assert len(report["runs"]) == 4  # three outcomes plus the preceding forecast
    assert report["score"]["warned"]["passed"] == 3
    assert all(event["outcome"] == "false alarm" for event in report["score"]["events"])


def hosted(current, previous=None, others=()):
    """Mock GitHub only at the read boundary, including the real artifact layout."""
    run = {**metadata(current), "head_branch": "main", "run_attempt": 1}
    job = dict(name="release journeys / android / s2", id=901, head_sha=run["head_sha"],
               run_attempt=1, conclusion="success")
    base = "repos/a/b/actions"
    now = f"{base}/runs/{run['id']}"
    journeys = results([step()])
    artifacts = []
    runs = [run, *others]
    docs = {
        f"{base}/workflows/e2e-ci.yml/runs?branch=main&per_page=100": {"workflow_runs": runs},
        f"{base}/artifacts?name=android-timing-v1&per_page=100": {"artifacts": artifacts},
        f"{now}/attempts/1/jobs?per_page=100": {"jobs": [job]},
        f"{now}/artifacts?per_page=100": {"artifacts": [
            dict(name="release-journey-android-s2-results", id=701,
                 digest="sha256:" + hashlib.sha256(journeys).hexdigest())]},
        f"{base}/artifacts/701/zip": journeys,
    }
    if previous:
        last = previous["runs"][-1]
        runs.append({**metadata(last["run_number"]), "head_branch": "main", "run_attempt": 2})
        payload = archive({"report.json": previous})
        artifacts.append(dict(name=timing.ARTIFACT, id=702, workflow_run={"id": last["id"]},
                              expired=False, digest="sha256:" + hashlib.sha256(payload).hexdigest(),
                              created_at=last["created_at"]))
        docs[f"{base}/artifacts/702/zip"] = payload
    return docs


def test_online_cold_start_retains_first_attempt_and_excludes_other_workflows():
    old = timing.collect("a/b", 101, hosted(1).__getitem__)
    assert old["runs"][0]["id"] == 101
    old = timing.collect("a/b", 102, hosted(2, old).__getitem__)
    unrelated = [{**metadata(3), "head_branch": "main", "event": "pull_request"},
                 {**metadata(4), "head_branch": "candidate-main", "event": "push"},
                 {**metadata(5), "head_branch": "main", "event": "workflow_dispatch"}]
    docs = hosted(6, old, unrelated)
    report = timing.collect("a/b", 106, docs.__getitem__)
    assert [r["id"] for r in report["runs"]] == [101, 102, 106]
    assert report["runs"][-1]["shards"]["s2"]["controls"]["layers"]["warning"]


def test_missing_main_report_is_a_gap_even_if_previous_history_is_recoverable():
    old = series(*(sample(i, [step()]) for i in (1, 2, 3)))
    missing = dict(**metadata(4), head_branch="main", conclusion="cancelled")
    report = timing.collect("a/b", 105, hosted(5, old, [missing]).__getitem__)
    assert [r["id"] for r in report["runs"]] == [101, 102, 103, 104, 105]
    assert not report["runs"][-2]["shards"]
    assert report["score"]["warned"] == {"deadline": 0, "passed": 0, "unscored": 1}
    assert report["runs"][-1]["shards"]["s2"]["controls"]["layers"]["warning"] is None


def test_unavailable_evidence_cannot_erase_previous_predictions_or_score_a_pass():
    old = series(*(sample(i, [step()]) for i in (1, 2, 3)))
    docs = hosted(4, old)
    docs["repos/a/b/actions/runs/104/artifacts?per_page=100"]["artifacts"].clear()
    report = timing.collect("a/b", 104, docs.__getitem__)
    assert report["score"]["warned"]["unscored"] == 1
    assert "unavailable" in timing.render(report).lower()


def test_warmup_shows_actual_measurements_and_missing_shards():
    docs = hosted(1)
    jobs = docs["repos/a/b/actions/runs/101/attempts/1/jobs?per_page=100"]["jobs"]
    jobs.append({**jobs[0], "id": 902, "name": "release journeys / android / s3"})
    report = timing.collect("a/b", 101, docs.__getitem__)
    summary = timing.render(report)
    assert "Collecting history" in summary and "0 warnings" not in summary
    assert "1 of 3 runs" in summary
    assert "layers" in summary and "3200 ms" in summary and "+200" in summary
    assert "1 of 2" in summary and "s3" in summary


def test_predictions_cannot_come_from_the_future_or_a_same_named_pr_artifact():
    old = series(sample(1, [step()]), sample(2, [step()]))
    docs = hosted(4, old, [{**metadata(3), "head_branch": "main", "event": "pull_request"}])
    artifacts = docs["repos/a/b/actions/artifacts?name=android-timing-v1&per_page=100"]["artifacts"]
    artifacts.append({**artifacts[0], "workflow_run": {"id": 103}, "id": 703})
    artifacts[0]["created_at"] = "2026-12-04T12:01:00Z"
    report = timing.collect("a/b", 104, docs.__getitem__)
    assert len(report["runs"]) == 1
    assert report["score"]["events"] == []


def test_score_uses_saved_prediction_even_when_recalculating_would_disagree():
    previous = series(*(sample(i, [step()]) for i in [1, 2, 3]))
    previous["runs"][-1]["shards"]["s2"]["controls"]["layers"]["warning"] = False
    late = sample(4, [step(ms=7000, phase="completion")], conclusion="failure")
    report = timing.build_report("a/b", previous["runs"], late)
    assert report["score"]["quiet"]["deadline"] == 1
    assert report["score"]["warned"]["deadline"] == 0


def test_render_escapes_control_text_in_tables_and_does_not_store_readiness():
    report = series(*(sample(i, [step("a|b`\n## unexpected")]) for i in [1, 2, 3]))
    text = timing.render(report)
    assert "a|b" not in text and "\n## unexpected" not in text
    assert "never retain me" not in text


def test_reject_rerun_foreign_history_corrupt_artifact_and_mislabeled_shard():
    docs = hosted(3)
    docs["repos/a/b/actions/workflows/e2e-ci.yml/runs?branch=main&per_page=100"]["workflow_runs"][0]["run_attempt"] = 2
    with pytest.raises(ValueError, match="first attempt"):
        timing.collect("a/b", 103, docs.__getitem__)
    old = series(sample(1, [step()]))
    old["repository"] = "foreign/repo"
    with pytest.raises(ValueError, match="history"):
        timing.collect("a/b", 102, hosted(2, old).__getitem__)
    docs = hosted(3)
    docs["repos/a/b/actions/artifacts/701/zip"] += b"changed"
    with pytest.raises(ValueError, match="digest"):
        timing.collect("a/b", 103, docs.__getitem__)
    with ZipFile(io.BytesIO(archive({"test-results/release-journey-android-s1/shared.a/result.json":
                                         {"id": "shared.b", "platform": "web"}}))) as z:
        with pytest.raises(ValueError, match="identity"):
            timing.read_shard("s1", 7, "success", z)
