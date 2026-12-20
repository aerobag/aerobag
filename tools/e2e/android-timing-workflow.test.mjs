// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { requireWebDependency } from "../../ui/web-app/scripts/web-workspace-require.mjs";

const { parse } = requireWebDependency("yaml");
const workflow = parse(readFileSync(new URL("../../.github/workflows/e2e-ci.yml", import.meta.url), "utf8"));
const job = workflow.jobs["qualification-result"];

test("Android timing follows the mandatory E2E verdict, including on failed first attempts", () => {
  const [gate, checkout, measure, upload, summary] = job.steps;
  assert.ok(job.needs.includes("release-journey-android"));
  assert.equal(gate.name, "Require every E2E lane");
  assert.equal(gate["continue-on-error"], undefined);
  assert.match(gate.run, /exit "\$failed"/);
  assert.deepEqual(job.permissions, { actions: "read", contents: "read" });
  for (const step of [checkout, measure, upload, summary]) {
    assert.equal(step["continue-on-error"], true);
    // An explicit status function overrides GitHub's implicit success() check.
    assert.match(step.if, /!cancelled\(\)/);
  }
  assert.match(checkout.if, /github\.ref == 'refs\/heads\/main'/);
  assert.match(checkout.if, /github\.run_attempt == '1'/);
  assert.match(checkout.if, /\(github\.event_name == 'push' \|\| github\.event_name == 'schedule'\)/);
  assert.equal(checkout.with["persist-credentials"], false);
  assert.match(measure.if, /steps\.timing-code\.outcome == 'success'/);
  assert.match(measure.run, /python3 tools\/ci\/android_timing\.py/);
  assert.match(upload.if, /steps\.timing\.outcome == 'success'/);
  assert.equal(upload.with.name, "android-timing-v1");
  assert.equal(summary.env.ARTIFACT_URL, "${{ steps.timing-upload.outputs.artifact-url }}");
});

test("the summary links to saved forecasts and never presents an unsaved one", t => {
  const summary = job.steps.find(step => step.name === "Show Android timing advisory");
  const dir = mkdtempSync(join(tmpdir(), "android-timing-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(join(dir, "android-timing"));
  writeFileSync(join(dir, "android-timing", "summary.md"), "2 warnings\n");
  const url = "https://github.com/a/b/actions/runs/1/artifacts/2";
  for (const outcome of ["success", "failure", "skipped"]) {
    const file = join(dir, outcome);
    execFileSync("bash", ["-eu", "-c", summary.run], {
      env: { ...process.env, RUNNER_TEMP: dir, GITHUB_STEP_SUMMARY: file, SAVED: outcome, ARTIFACT_URL: url },
    });
    const text = readFileSync(file, "utf8");
    assert.equal(text.includes("2 warnings"), outcome === "success");
    assert.equal(text.includes(url), outcome === "success");
    assert.equal(text.includes("No forecast was saved"), outcome !== "success");
  }
});

test("forecast inputs include unsuccessful Android shards with a stable job and artifact name", () => {
  const android = workflow.jobs["release-journey-android"];
  assert.equal(android.name, "release journeys / android / s${{ matrix.shard }}");
  const upload = android.steps.find(step => step.with?.name === "release-journey-android-s${{ matrix.shard }}-results");
  assert.match(upload.if, /always\(\)/);
  assert.ok(upload.with.path.includes("test-results/release-journey-android-s${{ matrix.shard }}"));
});
