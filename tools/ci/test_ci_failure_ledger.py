# SPDX-FileCopyrightText: 2026 Aerobag contributors
# SPDX-License-Identifier: AGPL-3.0-or-later

import pytest

from ci_failure_ledger import collect, summarize


def test_rerun_does_not_erase_original_failure_or_invent_client_identity():
    requests = []
    run = {"id": 7, "name": "E2E main", "event": "schedule", "head_sha": "server",
           "run_attempt": 2, "conclusion": "success", "created_at": "2026-12-13T01:00:00Z",
           "html_url": "https://github.com/aerobag/aerobag/actions/runs/7"}

    def fetch(path, *, pages=False):
        requests.append((path, pages))
        if "actions/runs?" in path:
            return [{"workflow_runs": []}, {"workflow_runs": [run]}]
        if path.endswith("attempts/1"):
            return {**run, "run_attempt": 1, "conclusion": "failure"}
        assert path.endswith("attempts/1/jobs?per_page=100") and pages
        return [{"jobs": []}, {"jobs": [{"id": 8, "name": "native", "html_url": "job-url",
                "conclusion": "failure", "steps": [{"name": "Install SDK", "conclusion": "failure"}]}]}]

    ledger = collect("aerobag/aerobag", "2026-12-12", "2026-12-13", {}, fetch)
    assert ledger["summary"]["first_attempt_reds"] == 1
    assert ledger["summary"]["recovered_after_rerun"] == 1
    assert ledger["summary"]["red_families"] == {"unclassified": 1}
    result = ledger["runs"][0]
    assert result["first_attempt"]["failed_jobs"][0]["failed_steps"] == ["Install SDK"]
    assert result["identities"]["client"] is None
    assert result["identities"]["workflow_head"] == "server"
    assert all("/attempts/2" not in path for path, _ in requests)


def test_canceled_and_pending_runs_are_not_counted_as_clean_first_attempts():
    runs = [{"first_attempt": {"conclusion": value}, "latest": {"conclusion": value}}
            for value in [None, "cancelled", "success", "failure"]]
    assert summarize(runs) == {
        "runs_observed": 4, "terminal_first_attempts": 2, "first_attempt_reds": 1,
        "first_attempt_red_fraction": .5, "recovered_after_rerun": 0,
        "canceled_first_attempts": 1, "pending_first_attempts": 1,
        "red_families": {"unclassified": 1},
    }


def test_search_cap_fails_instead_of_reporting_a_biased_rate():
    with pytest.raises(ValueError, match="shorter window"):
        collect("a/b", "2026-12-01", "2026-12-13", {},
                lambda *args, **kwargs: [{"workflow_runs": [{}] * 1000}])


def test_api_preserves_every_json_page_without_requiring_newer_gh_flags(monkeypatch):
    import ci_failure_ledger
    pages = '{"workflow_runs": [{"id": 1}]}\n{\n "workflow_runs": [{"id": 2}]\n}\n'
    def output(command, **kwargs):
        assert command == ["gh", "api", "repos/a/b/actions/runs", "--paginate"]
        return pages
    monkeypatch.setattr(ci_failure_ledger.subprocess, "check_output", output)
    assert ci_failure_ledger.api("repos/a/b/actions/runs", pages=True) == [
        {"workflow_runs": [{"id": 1}]}, {"workflow_runs": [{"id": 2}]},
    ]
