// SPDX-FileCopyrightText: 2026 Aerobag contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { createJourneyRuntime } from "./release-journey-runtime.mjs";
import { openTacReferenceDocument } from "./release-journey-implementations.mjs";
import { E2E_TIMING, ObservationTimeoutError } from "./transition-contract.mjs";

function referenceModel(t, platform, { focusDelay = 3500, outcome = "ready" } = {}) {
  const artifactDir = mkdtempSync(join(tmpdir(), "aerobag-tac-reference-"));
  t.after(() => rmSync(artifactDir, { recursive: true, force: true }));
  const launcher = "chart-family-button";
  const accessory = platform === "web" ? "tray-option-accessory-tac" : "chart-reference-button";
  let clock = 0, openedAt = null, page = null;
  const actions = [];
  const driver = {
    platform,
    async readSessionRevision() { return 1; },
    async readElement(id) {
      if (id === "page:plate") return page === "plate" ? { id } : null;
      if (id === launcher) return { id, enabled: true };
      assert.equal(id, accessory);
      if (openedAt === null || outcome === "absent") return null;
      return { id, enabled: outcome !== "disabled", visible: true,
        disabled_reason: `window-focus:${clock - openedAt >= focusDelay && outcome !== "unfocused"}` };
    },
    async readAction(id) {
      const element = await this.readElement(id);
      if (id === launcher) return element;
      return element?.enabled && clock - openedAt >= focusDelay && outcome !== "unfocused" ? element : null;
    },
    async performAction(id) {
      actions.push(id);
      if (id === launcher) {
        if (outcome !== "lost-launcher-click") openedAt = clock;
        return;
      }
      assert.equal(id, accessory);
      assert.ok(await this.readAction(id), "visible but unfocused controls cannot receive input");
      if (outcome !== "lost-accessory-click") page = outcome === "wrong-page" ? "map" : "plate";
    },
  };
  const runtime = createJourneyRuntime({ journey: { id: "test.tac-reference", assertions: [] }, platform, driver, artifactDir });
  const transition = runtime.transition;
  runtime.transition = (description, contract) => transition(description, {
    ...contract,
    scheduler: { now: () => clock, setTimeout, clearTimeout },
    waitForObservation: async () => { clock += 50; },
  });
  return { runtime, actions, launcher, accessory };
}

for (const platform of ["android", "web"]) {
  for (const focusDelay of [0, 3500]) {
    test(`${platform}: TAC menu completion requires input readiness (${focusDelay}ms focus delay)`, async t => {
      const model = referenceModel(t, platform, { focusDelay });
      await openTacReferenceDocument(model.runtime);
      assert.deepEqual(model.actions, [model.launcher, model.accessory]);
      const [opening, navigation] = model.runtime.result.diagnostics.user_transitions;
      assert.ok(opening.response_ms >= focusDelay, "menu opening owns the wait for its interactive content");
      assert.ok(opening.response_ms < E2E_TIMING.userTransitionDeadlineMs);
      assert.ok(navigation.ready_ms < E2E_TIMING.localReadyMs);
    });
  }
  for (const outcome of ["unfocused", "disabled", "absent", "lost-launcher-click", "late-focus"]) {
    test(`${platform}: TAC menu rejects ${outcome} within its existing deadline`, async t => {
      const model = referenceModel(t, platform, {
        outcome, focusDelay: outcome === "late-focus" ? E2E_TIMING.userTransitionDeadlineMs + 50 : 3500,
      });
      await assert.rejects(openTacReferenceDocument(model.runtime), error => {
        assert.ok(error instanceof ObservationTimeoutError, error.message);
        assert.match(error.message, /open TAC family choices/);
        assert.equal(error.diagnostics.timeout_ms, E2E_TIMING.userTransitionDeadlineMs);
        return true;
      });
      assert.deepEqual(model.actions, [model.launcher], "never retry opening or tap an unready accessory");
    });
  }
  for (const outcome of ["lost-accessory-click", "wrong-page"]) {
    test(`${platform}: TAC reference rejects ${outcome} without retrying input`, async t => {
      const model = referenceModel(t, platform, { outcome, focusDelay: 0 });
      await assert.rejects(openTacReferenceDocument(model.runtime), error => {
        assert.ok(error instanceof ObservationTimeoutError, error.message);
        assert.match(error.message, /open TAC reference document/);
        return true;
      });
      assert.deepEqual(model.actions, [model.launcher, model.accessory]);
    });
  }
}
