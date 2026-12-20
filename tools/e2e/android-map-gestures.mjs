// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import { E2E_TIMING } from "./transition-contract.mjs";

const MAP_FOLLOW_PREFIX = "parity:map-follow-state:";

function parseMapFollowTag(tag) {
  const match = /^parity:map-follow-state:following:(0|1):ownship-x:(-?\d+):ownship-y:(-?\d+):center-x:(-?\d+):center-y:(-?\d+):zoom-centi:(-?\d+)$/.exec(tag);
  if (!match) return null;
  return {
    following: match[1] === "1",
    ownshipX: Number(match[2]),
    ownshipY: Number(match[3]),
    centerX: Number(match[4]),
    centerY: Number(match[5]),
    zoomCenti: Number(match[6]),
    tag,
  };
}

export function mapFollowOffsetPx(probe) {
  return Math.hypot(probe.ownshipX - probe.centerX, probe.ownshipY - probe.centerY);
}

export function readMapFollowProbe(driver) {
  const node = driver.readScalarProjection(MAP_FOLLOW_PREFIX)[0] ?? null;
  const state = node?.["state-description"];
  return state ? parseMapFollowTag(`${MAP_FOLLOW_PREFIX}${state}`) : null;
}

export async function readFollowingMapTarget(driver, readiness) {
  const started = performance.now();
  const target = await driver.readMapGestureTarget("drag");
  const following = parseMapFollowTag(target?.followTag ?? "")?.following;
  readiness.push({
    snapshot_ms: Math.round(performance.now() - started),
    following, bounds: target?.bounds, point: target?.point,
  });
  if (readiness.length > 8) readiness.shift();
  return following ? target : null;
}

export function dragFollowingMap(driver, result, nativeTransition, readiness) {
  return nativeTransition(result, "map drag keeps CTR engaged with an offset ownship", {
    ready: () => readFollowingMapTarget(driver, readiness),
    diagnose: () => readiness,
    act: (target) => driver.drag("map-surface", { x: 240, y: 0 }, target),
    complete: () => readMapFollowProbe(driver),
    completionSatisfied: (probe) => Boolean(probe?.following && mapFollowOffsetPx(probe) >= 80),
    responseTimeoutMs: E2E_TIMING.userTransitionDeadlineMs,
  });
}

const SPOT_ID = "parity:map-selection-selected:SPOT";

// The projection joins the header and its second line (coordinates) with
// a space. Require an entire signed integer after the Elev label.
function spotHasElevation({ tray, selected }) {
  return tray && selected?.id === SPOT_ID && /(?:^| · )Elev -?\d+(?=\s|$)/.test(selected.text);
}

export async function inspectTerrainSpot(driver, result, nativeTransition) {
  let point;
  const readSelection = async () => ({
    tray: Boolean(await driver.readElement("map-selection-tray")),
    selected: (await driver.readProjection("parity:map-selection-selected:"))[0] ?? null,
  });
  const opened = await nativeTransition(result, "inspect an exposed map point", {
    ready: () => driver.readMapGestureTarget("inspect"),
    act: (target) => {
      point = target.point;
      return driver.activateMapInspection(target);
    },
    complete: readSelection,
    completionSatisfied: (state) => Boolean(state.tray && state.selected &&
      (state.selected.id !== SPOT_ID || spotHasElevation(state))),
  });
  // Exposed screen pixels can still select a nearby airport or navaid.
  if (opened.selected.id === SPOT_ID) return { point, text: opened.selected.text };
  const action = "map-selection-item:navaid-SPOT";
  const spot = await nativeTransition(result, "select SPOT with terrain elevation", {
    ready: () => driver.readAction(action),
    act: (target) => driver.performAction(action, target),
    complete: readSelection,
    completionSatisfied: spotHasElevation,
  });
  return { point, text: spot.selected.text };
}
