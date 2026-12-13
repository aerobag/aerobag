// SPDX-FileCopyrightText: 2026 Aerobag contributors
// SPDX-License-Identifier: AGPL-3.0-or-later

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";
import test from "node:test";
import { requireWebDependency } from "../../ui/web-app/scripts/web-workspace-require.mjs";
import { E2E_TIMING, performTransition, ObservationTimeoutError } from "./transition-contract.mjs";

// Load the actual CLI-owned helper without starting its main/device lifecycle.
const ts = requireWebDependency("typescript");
const source = ts.createSourceFile("native.mjs",
  readFileSync(new URL("./run-android-e2e-suite.mjs", import.meta.url), "utf8"),
  ts.ScriptTarget.Latest, true, ts.ScriptKind.JS);
const declaration = source.statements.find(node => ts.isFunctionDeclaration(node) && node.name.text === "activateDestinationLeg");
assert.ok(declaration);

function model(outcome) {
  let clock = 0, open = false, activatedAt = null, guidance = "old-row";
  const target = "component:fpc:target:Waypoint:waypoint";
  const actions = [], timings = [];
  const driver = {
    async readAction(id) {
      assert.equal(id, "activate_leg");
      return open && clock >= 3500 ? { id } : null;
    },
    async readElement(id) {
      assert.equal(id, "plan-row-tray-scrim");
      return open ? { id } : null;
    },
    async readProjection(prefix) {
      assert.equal(prefix, "parity:plan-state:");
      return [{ id: `${prefix}rows:2:active:unrelated-highlight:from:origin:to:${guidance}` }];
    },
    async performAction(id) {
      actions.push(id);
      if (outcome === "lost-click") return;
      activatedAt = clock;
      if (outcome !== "guidance-first") open = false;
      if (outcome === "guidance-first") guidance = target;
    },
  };
  const context = {
    nativeSemanticDriver: () => driver,
    routeDestination: route => route.split(" ").at(-1),
    queryAndroidSemanticNodes: () => [{ text: "KPAE", "resource-id": `parity:plan-row:${target}` }],
    androidTag: node => node["resource-id"],
    activateAndroidNode: async () => { open = true; actions.push("open"); },
    nativeTransition: async (_result, description, contract) => (await performTransition(description, {
      ...contract, readinessSamples: 1, completionSamples: 1,
      scheduler: { now: () => clock, setTimeout, clearTimeout },
      onTiming: timing => timings.push(timing),
      waitForObservation: async () => {
        clock += 50;
        if (activatedAt !== null && clock - activatedAt >= 500) {
          if (outcome === "guidance-first") open = false;
          else if (outcome !== "wrong-target") guidance = target;
        }
      },
    })).value,
  };
  const activate = runInNewContext(`(${declaration.getText(source)})`, context);
  return { activate: () => activate("modeled-device", {}, "KRNT KPAE"), actions, timings, target,
    get guidance() { return guidance; }, get open() { return open; } };
}

for (const outcome of ["closure-first", "guidance-first", "wrong-target", "lost-click"]) {
  test(`legacy native activation owns focus and exact guidance (${outcome})`, async () => {
    const m = model(outcome);
    if (["wrong-target", "lost-click"].includes(outcome)) {
      await assert.rejects(m.activate(), ObservationTimeoutError);
    } else {
      await m.activate();
      assert.equal(m.guidance, m.target);
      assert.equal(m.open, false);
    }
    assert.deepEqual(m.actions, ["open", "activate_leg"]);
    assert.equal(m.timings[0].response_ms, 3500);
    assert.ok(m.timings[0].response_ms < E2E_TIMING.userTransitionDeadlineMs);
  });
}

for (const outcome of ["ready", "unfocused"]) {
  test(`legacy native plate opening uses target-owned readiness (${outcome})`, async () => {
    const helper = source.statements.find(node => ts.isFunctionDeclaration(node) && node.name.text === "openPlateFromAirportInspector");
    let clock = 0, folder = false, plate = false;
    const actions = [];
    const tile = { "resource-id": "parity:plate-folder-tile:RNAV35", visible: "true", enabled: "true" };
    const driver = {
      async readAction(id) {
        if (id === "plates") return { id };
        assert.equal(id, tile["resource-id"]);
        return folder && clock >= 3500 && outcome === "ready" ? tile : null;
      },
      async performAction(id) { assert.equal(id, "plates"); actions.push(id); folder = true; },
    };
    const open = runInNewContext(`(${helper.getText(source)})`, {
      nativeSemanticDriver: () => driver,
      inspectAirportFromChartSearch: async () => {},
      recordStep: () => {},
      PLATE_FOLDER_TILE_PREFIX: "parity:plate-folder-tile:", PLATE_SURFACE_TAG: "plate-surface",
      queryAndroidSemanticNodes: (_serial, _prefix, options) => {
        // Reachability options belong to readAction, not this projection API.
        assert.deepEqual(JSON.parse(JSON.stringify(options)), { prefix: true });
        return folder ? [tile] : [];
      },
      androidTag: node => node["resource-id"],
      findNodeByScrolling: async () => tile,
      queryExactAndroidNode: (_serial, tag) => tag === "plate-surface" ? (plate ? { tag } : null) : tile,
      activateAndroidNode: async () => { assert.ok(clock >= 3500); actions.push("tile"); plate = true; },
      nativeTransition: async (_result, description, contract) => (await performTransition(description, {
        ...contract, readinessSamples: 1, completionSamples: 1,
        scheduler: { now: () => clock, setTimeout, clearTimeout },
        waitForObservation: async () => { clock += 50; },
      })).value,
    });
    if (outcome === "ready") {
      await open("modeled-device", {}, "KPLU", "RNAV 35");
      assert.deepEqual(actions, ["plates", "tile"]);
    } else {
      await assert.rejects(open("modeled-device", {}, "KPLU", "RNAV 35"), ObservationTimeoutError);
      assert.deepEqual(actions, ["plates"]);
    }
  });
}
