// SPDX-FileCopyrightText: 2026 Aerobag contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { createJourneyRuntime } from "./release-journey-runtime.mjs";
import { AUDITED_JOURNEY_FILES, auditQualificationJourneys, auditJourneyStructure, discoverJourneyConsumers } from "./journey-structure-audit.mjs";
import { requireWebDependency } from "../../ui/web-app/scripts/web-workspace-require.mjs";
import { E2E_TIMING, ObservationTimeoutError } from "./transition-contract.mjs";

function model(t, platform, outcome = "ready") {
  const artifactDir = mkdtempSync(join(tmpdir(), "aerobag-open-control-"));
  t.after(() => rmSync(artifactDir, { recursive: true, force: true }));
  let clock = 0, opened = false, choice = "old", value = "old", selected = false;
  const actions = [];
  const driver = {
    platform,
    async readSessionRevision() { return 1; },
    async readAction(id) {
      if (id === "launcher") return { id };
      if (outcome === "observation-error" && opened) throw new Error("provider unavailable");
      if (!opened || id !== choice || clock < 3500 || outcome === "unfocused") return null;
      return { id };
    },
    async performAction(id) { actions.push(id); opened = outcome !== "lost-click"; },
    async readOption() { return { id: "choice" }; },
    async selectOption() { actions.push("choose"); selected = true; },
  };
  const runtime = createJourneyRuntime({ journey: { id: "test.interactive-control", assertions: [] },
    platform, driver, artifactDir });
  const transition = runtime.transition;
  runtime.transition = (description, contract) => transition(description, {
    ...contract, scheduler: { now: () => clock, setTimeout, clearTimeout },
    waitForObservation: async () => {
      clock += 50;
      // Unmount/replacement happens independently of focus and result publication.
      if (clock >= 100) choice = "replacement";
      if (selected && clock >= 500 && outcome !== "wrong-result") value = "requested";
    },
  });
  return { runtime, actions, target: async () => opened ? choice : null,
    readResult: async () => ({ value }), get clock() { return clock; } };
}

for (const platform of ["web", "android"]) {
  test(`${platform}: opening follows replacement identity and delayed focus within the original budget`, async t => {
    const m = model(t, platform);
    const control = await m.runtime.openControl("open choices", "launcher", m.target);
    assert.equal(control.id, "replacement");
    assert.deepEqual(m.actions, ["launcher"]);
    assert.ok(m.clock >= 3500 && m.clock < E2E_TIMING.userTransitionDeadlineMs);
  });
  for (const outcome of ["lost-click", "unfocused", "observation-error"]) {
    test(`${platform}: opening preserves ${outcome} as failure without repeating input`, async t => {
      const m = model(t, platform, outcome);
      await assert.rejects(m.runtime.openControl("open choices", "launcher", m.target),
        outcome === "observation-error" ? /provider unavailable/ : ObservationTimeoutError);
      assert.deepEqual(m.actions, ["launcher"]);
    });
  }
  for (const outcome of ["ready", "wrong-result"]) {
    test(`${platform}: chooseOption retains raw state and the caller's acceptance predicate (${outcome})`, async t => {
      const m = model(t, platform, outcome);
      const operation = m.runtime.chooseOption("choose requested", "launcher", "choice", {
        complete: m.readResult, completionSatisfied: state => state.value === "requested",
      });
      if (outcome === "ready") assert.deepEqual(await operation, { value: "requested" });
      else await assert.rejects(operation, error => {
        assert.ok(error instanceof ObservationTimeoutError);
        assert.deepEqual(error.diagnostics.last_value, { value: "old" });
        return true;
      });
      assert.deepEqual(m.actions, ["choose"]);
    });
  }
}

test("interactive-control identity contract is type checked, including rejected visibility predicates", t => {
  const ts = requireWebDependency("typescript");
  const directory = mkdtempSync(join(tmpdir(), "aerobag-control-types-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const helper = fileURLToPath(new URL("./interactive-control.mjs", import.meta.url));
  const fixture = join(directory, "caller.mjs");
  writeFileSync(fixture, `// @ts-check
import { openInteractiveControl } from ${JSON.stringify(helper)};
/** @type {import(${JSON.stringify(helper)}).ControlRuntime} */
const runtime = {driver: {readAction: async () => ({})}, action: async (_d, _id, c) => c.complete()};
openInteractiveControl(runtime, "open", "launcher", "choice");
openInteractiveControl(runtime, "open", "launcher", async () => "choice");
// @ts-expect-error completion booleans cannot substitute for input identity
openInteractiveControl(runtime, "open", "launcher", async () => true);
// @ts-expect-error visible objects cannot substitute for input identity
openInteractiveControl(runtime, "open", "launcher", async () => ({visible: true}));
`);
  const program = ts.createProgram([helper, fixture], {
    allowJs: true, checkJs: true, noEmit: true, strict: true, skipLibCheck: true,
    target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.NodeNext,
    moduleResolution: ts.ModuleResolutionKind.NodeNext, types: [],
  });
  assert.deepEqual(ts.getPreEmitDiagnostics(program).map(d => ts.flattenDiagnosticMessageText(d.messageText, "\n")), []);
});

test("known interactive launchers cannot bypass the readiness family", () => {
  for (const launcher of ["chart-family-button", "ownship-source-button", "plate-load-button", "plan-row:example"]) {
    const source = `async function caller(runtime) {
      await runtime.action("anything", ${JSON.stringify(launcher)}, { complete: () => runtime.driver.readElement("visible") });
    }`;
    assert.match(auditJourneyStructure(source)[0].message, /interactive surface must use/);
  }
  const oldCopy = `async function duplicate(runtime) { const target = "chart-reference-button"; }`;
  assert.match(auditJourneyStructure(oldCopy)[0].message, /belongs to openTacReferenceDocument/);
});

test("opening target resolvers cannot perform input, including through named callbacks", () => {
  const source = `async function chooseTarget(runtime) { await runtime.action("click", "button", {complete: async () => true}); }
    async function caller(runtime) { await runtime.openControl("open", "launcher", chooseTarget); }`;
  assert.ok(auditJourneyStructure(source).some(v => /openControl callback invokes mutating/.test(v.message)));
});

test("new consumers are discovered even when omitted from the manual audit list", t => {
  const root = mkdtempSync(join(tmpdir(), "aerobag-consumer-audit-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const path of AUDITED_JOURNEY_FILES) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), "// No calls in this isolated audit fixture.\n");
  }
  mkdirSync(join(root, "tools/e2e/nested"), { recursive: true });
  writeFileSync(join(root, "tools/e2e/nested/new-helper.mjs"),
    'export async function helper(runtime) { await openInteractiveControl(runtime, "open", "launcher", "choice"); }');
  writeFileSync(join(root, "tools/e2e/ignored.test.mjs"), 'runtime.action("test only");');
  writeFileSync(join(root, "tools/e2e/unrelated.mjs"), 'export const value = 3;');
  assert.deepEqual(discoverJourneyConsumers(root), ["tools/e2e/nested/new-helper.mjs"]);
  const violations = auditQualificationJourneys(root);
  assert.equal(violations.length, 1);
  assert.equal(violations[0].filename, "tools/e2e/nested/new-helper.mjs");
  assert.match(violations[0].message, /missing from AUDITED_JOURNEY_FILES/);
});

test("shell touches are forbidden even in act, transport modules, and unregistered helpers", t => {
  const root = mkdtempSync(join(tmpdir(), "aerobag-touch-audit-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const path of AUDITED_JOURNEY_FILES) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), "");
  }
  mkdirSync(join(root, "tools/e2e/nested"));
  const offenders = {
    "tools/e2e/run-android-e2e-suite.mjs": 'nativeTransition(result, "drag", { act: p => adb(serial, ["shell", "input", "touchscreen", "swipe", p.x, p.y]) });',
    "tools/e2e/semantic-journey-driver.mjs": 'adb(this.serial, ["shell", "input", "tap", x, y]);',
    "tools/e2e/android-harness.mjs": 'const args = ["shell", "input", "-d", display, "motionevent", "DOWN"];',
    "tools/e2e/nested/helper.mjs": 'runAdb(serial, ["shell", "cmd input touchscreen draganddrop 1 2 3 4"]);',
    "ui/web-app/scripts/helper.mjs": 'exec(`adb -s ${serial} shell input tap ${x} ${y}`);',
  };
  for (const [path, source] of Object.entries(offenders)) writeFileSync(join(root, path), source);
  writeFileSync(join(root, "tools/e2e/keys.mjs"), 'adb(serial, ["shell", "input", "keyevent", code]);');
  writeFileSync(join(root, "tools/e2e/fake.test.mjs"), 'adb(serial, ["shell", "input", "tap", x, y]);');
  const errors = auditQualificationJourneys(root);
  assert.deepEqual(errors.map(e => e.filename).sort(), Object.keys(offenders).sort());
  for (const error of errors) assert.match(error.message, /semantic driver/);
});

test("map actions consume readiness and keep physical input out of observations", () => {
  const errors = auditJourneyStructure(`nativeTransition(result, "inspect", {
    ready: () => driver.readMapGestureTarget("inspect"),
    act: async target => driver.activateMapInspection(await driver.readMapGestureTarget("inspect")),
    complete: () => tapRetainedAndroidTarget(serial, target),
  });`);
  assert.ok(errors.some(e => /rediscover.*readMapGestureTarget/.test(e.message)));
  assert.ok(errors.some(e => /complete callback invokes mutating.*tapRetainedAndroidTarget/.test(e.message)));
});
