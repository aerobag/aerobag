#!/usr/bin/env node

// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import { spawnSync } from "node:child_process";
import { ANDROID_TRANSITION_EVIDENCE } from "./android-observation-contract.mjs";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  assertNoAerobagAnr,
  activateAndroidNode,
  ANDROID_PACKAGE,
  acceptDisclaimerIfPresent,
  adb,
  adbBestEffort,
  androidImeShown,
  androidNodeLabel,
  androidJourneyEpochMs,
  androidFailureResult,
  createNativeAndroidResult as createTestResult,
  androidOfflinePackagesVisible,
  androidRuntimeReadyForJourney,
  androidRuntimeUiVisible,
  androidTag,
  captureAndroidFailureDiagnostics,
  clearAerobagPersistedLiveFeeds,
  currentAerobagPid,
  destinationCenterProjectionEvidence,
  dumpAndroid,
  findNode,
  findNodeByScrolling,
  findNodes,
  hasAndroidTag,
  hasAndroidText,
  launchFreshAndroidApp,
  lockAndroidRotation,
  pressKey,
  queryAndroidExactProjection,
  queryAndroidSemanticNodes,
  queryAndroidRuntimeReadyForJourney,
  queryAndroidStartupProjection,
  rectOfBounds,
  renderedFlightPlanSignature,
  restoreAndroidRotationState,
  runWithAndroidCleanup,
  saveAndroidRotationState,
  scanAerobagLogcat,
  screencapPng,
  seedAerobagPrivateFiles,
  setAerobagPrivateSentinel,
  setAndroidWallClockAndWait,
  useAndroidFixtureNetwork,
  scrollUntilTag,
  swipe,
  setAndroidRotation,
  shutdownAndroidSemanticDrivers,
  waitFor,
  waitForAndroidInteractiveRuntime,
  waitForAndroidSemanticEvent,
  waitForAndroidOrientation,
} from "./android-harness.mjs";
import { loadAndroidSmokeFixture } from "./android-smoke-fixture.mjs";
import { LOCAL_PERSISTENCE_PROJECTION, persistenceReceiptFromNode, restartAndroidAfterPersistence } from "./android-persistence.mjs";
import { clampDragEndpoint } from "./gesture-geometry.mjs";
import { loadReleaseJourneyFixture } from "./release-journey-fixture.mjs";
import {
  offlineSyncButtonIsIdle,
  releaseJourneyImplementation,
} from "./release-journey-implementations.mjs";
import { RELEASE_JOURNEYS } from "./release-journey-registry.mjs";
import { executeReleaseJourney, persistJourneyResult } from "./release-journey-runtime.mjs";
import {
  androidElementEnabled, AndroidSemanticJourneyDriver, editSemanticText,
} from "./semantic-journey-driver.mjs";
import {
  assertConditionRemains,
  E2E_TIMING,
  observeUntil,
  performTransition,
} from "./transition-contract.mjs";

const DEFAULT_ROUTE = "KRNT KPWT";
const CTR_STRESS_ROUTE = "KRNT KPDX";
const ROTATION_ROUTE = "KRNT KPWT KPLU";
const DEFAULT_PACKAGE_SOURCE_PORT = process.env.PACKAGE_SOURCE_PORT ?? "8083";
const OFFLINE_REGION_IDS = ["ak", "ec", "nc", "ne", "nw", "pac", "sc", "se", "sw"];
const ROUTE_OVERLAY_PREFIX = "parity:flight-plan-route-overlay:";
const MAP_FOLLOW_PREFIX = "parity:map-follow-state:";
const PLATE_SURFACE_TAG = "parity:plate-surface";
const PLATE_FOLDER_TILE_PREFIX = "parity:plate-folder-tile:";
const E2E_ARTIFACT_DIR = process.env.AEROBAG_E2E_ARTIFACT_DIR ?? join(tmpdir(), "aerobag-e2e-artifacts");
const ROTATION_LIVE_FEED_FIXTURE = process.env.AEROBAG_ROTATION_LIVE_FEED_FIXTURE ??
  (process.env.AEROBAG_TEST_ARTIFACTS_ROOT
    ? join(process.env.AEROBAG_TEST_ARTIFACTS_ROOT, "e2e/android-rotation-live-feed")
    : "");
const LIVE_FEED_PROMOTION_SENTINEL = "e2e-live-feed-promotion.pause";
const LIVE_FEED_PROMOTION_PAUSE_MARKER = "E2E live-feed promotion paused";

function nativeSemanticDriver(serial) {
  return new AndroidSemanticJourneyDriver(serial, {
    resetApp: async () => {
      throw new Error("native journey reset must be performed by its explicit bootstrap");
    },
  });
}

async function nativeTransition(result, description, contract) {
  const completed = await performTransition(description, {
    ...contract,
    completionSamples: contract.completionSamples ?? ANDROID_TRANSITION_EVIDENCE.completionSamples,
    onTiming(timing) {
      result.diagnostics.userTransitions ??= [];
      result.diagnostics.userTransitions.push(timing);
      contract.onTiming?.(timing);
    },
  });
  recordStep(
    result,
    description,
    `${completed.timing.response_ms}ms response, ${completed.timing.total_ms}ms total` +
      (completed.timing.response_target_met
        ? ""
        : `, missed ${completed.timing.response_target_ms}ms target`),
  );
  return completed.value;
}

function usage() {
  console.log(`Usage:
  node tools/e2e/run-android-e2e-suite.mjs [--serial emulator-5554] [--route "KRNT KPWT"] [--package-source-port 8083] [--package-source-device-port 8083] [--android-smoke-fixture fixture.json] [--release-fixture fixture.json] [--no-sync-offline-packages] [--sync-all-available-packages] [--test TEST_ID] [--json]

Runs Android end-to-end UI tests against an installed Aerobag app.
When a clean emulator starts on Offline Packages, the runner syncs the NW
package set through the app UI before running the route smoke. Compact
publications may use --sync-all-available-packages to skip searches for region
toggles that are not present in that publication.`);
}

function parseArgs(argv) {
  const args = {
    serial: process.env.ANDROID_SERIAL ?? "",
    route: DEFAULT_ROUTE,
    packageSourcePort: DEFAULT_PACKAGE_SOURCE_PORT,
    packageSourceDevicePort: process.env.AEROBAG_ANDROID_PACKAGE_SOURCE_DEVICE_PORT ??
      process.env.ANDROID_PACKAGE_SOURCE_DEVICE_PORT ?? "",
    syncOfflinePackages: true,
    syncAllAvailablePackages: false,
    androidSmokeFixture: process.env.AEROBAG_ANDROID_SMOKE_FIXTURE ??
      (process.env.AEROBAG_TEST_ARTIFACTS_ROOT
        ? join(process.env.AEROBAG_TEST_ARTIFACTS_ROOT, "e2e/android-smoke-publication/fixture.json")
        : ""),
    releaseFixture: process.env.AEROBAG_RELEASE_JOURNEY_FIXTURE ?? "",
    test: "",
    json: false,
  };
  for (let i = 2; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "-h" || arg === "--help") {
      args.help = true;
    } else if (arg === "--serial") {
      args.serial = argv[++i] ?? "";
    } else if (arg === "--route") {
      args.route = argv[++i] ?? "";
    } else if (arg === "--package-source-port") {
      args.packageSourcePort = argv[++i] ?? "";
    } else if (arg === "--package-source-device-port") {
      args.packageSourceDevicePort = argv[++i] ?? "";
    } else if (arg === "--no-sync-offline-packages") {
      args.syncOfflinePackages = false;
    } else if (arg === "--sync-all-available-packages") {
      args.syncAllAvailablePackages = true;
    } else if (arg === "--test") {
      args.test = argv[++i] ?? "";
    } else if (arg === "--android-smoke-fixture") {
      args.androidSmokeFixture = argv[++i] ?? "";
    } else if (arg === "--release-fixture") {
      args.releaseFixture = argv[++i] ?? "";
    } else if (arg === "--json") {
      args.json = true;
    } else {
      throw new Error(`unknown argument: ${arg}`);
    }
  }
  args.packageSourceDevicePort ||= args.packageSourcePort;
  return args;
}


function recordStep(result, name, detail = undefined) {
  result.steps.push({
    name,
    status: "ok",
    ...(detail === undefined ? {} : { detail }),
  });
  console.log(`ok - ${name}${detail === undefined ? "" : `: ${detail}`}`);
}

function recordCheck(result, name, value, detail = undefined) {
  result.checks[name] = { pass: Boolean(value), ...(detail === undefined ? {} : { detail }) };
  if (!value) {
    throw new Error(`${name} failed${detail === undefined ? "" : `: ${detail}`}`);
  }
}

function summarizeUi(xml) {
  const tags = findNodes(xml, (node) => androidTag(node))
    .map((node) => androidTag(node))
    .slice(0, 80);
  const texts = findNodes(xml, (node) => (node.text ?? "").trim().length > 0)
    .map((node) => node.text.trim())
    .filter(Boolean)
    .slice(0, 80);
  return { tags, texts };
}

function throwWithUi(serial, message) {
  const xml = dumpAndroid(serial);
  const summary = summarizeUi(xml);
  throw new Error(`${message}; visibleTags=${JSON.stringify(summary.tags)}; visibleTexts=${JSON.stringify(summary.texts)}`);
}

function hasAndroidTextContaining(xml, text) {
  return findNode(xml, (node) => (node.text ?? "").includes(text)) !== null;
}

function offlinePackagesVisible(xml) {
  return androidOfflinePackagesVisible(xml);
}

function disclaimerVisible(xml) {
  return findNode(xml, (node) => hasAndroidTag(node, "parity:disclaimer-accept-button")) !== null;
}

function runtimeUiVisible(xml) {
  return androidRuntimeUiVisible(xml);
}

function queryOfflineSyncButton(serial) {
  return queryExactAndroidNode(serial, "parity:offline-sync-button", true);
}

function queryExactAndroidNode(serial, tag, includeDescendantText = false) {
  return queryAndroidExactProjection(serial, tag, { includeDescendantText })[0] ?? null;
}

function queriedOfflineSyncIsIdle(node) {
  if (!node) return false;
  return offlineSyncButtonIsIdle({
    enabled: androidElementEnabled(node),
    text: node.text ?? "",
  });
}

async function observeAndroidStartupState(
  serial,
  description,
  timeoutMs = E2E_TIMING.startupMs,
  accept = (startup) => startup?.ready === "true" || startup?.page === "OfflinePackages",
) {
  return (await observeUntil(description, () => {
    const startup = queryAndroidStartupProjection(serial);
    return accept(startup) ? startup : null;
  }, {
    timeoutMs,
    intervalMs: E2E_TIMING.resourcePollIntervalMs,
  })).value;
}

async function ensureOfflinePackagesReady(
  serial,
  result,
  { packageSourcePort, packageSourceDevicePort, syncOfflinePackages, syncAllAvailablePackages, keepIntroduction = false },
) {
  if (packageSourcePort && packageSourceDevicePort) {
    adbBestEffort(serial, [
      "reverse",
      `tcp:${packageSourceDevicePort}`,
      `tcp:${packageSourcePort}`,
    ]);
  }

  let startup = await observeAndroidStartupState(
    serial,
    "runtime or offline package UI ready",
  );

  if (await acceptDisclaimerIfPresent(serial, { keepIntroduction })) {
    recordStep(result, "disclaimer accepted");
    startup = await observeAndroidStartupState(serial, "startup state after disclaimer");
  }
  if (startup.ready === "true" && startup.page !== "OfflinePackages") {
    recordStep(result, "offline packages ready", "runtime already available");
    return;
  }
  if (!syncOfflinePackages) {
    throwWithUi(serial, "offline packages are required but sync is disabled");
  }

  await observeAndroidStartupState(
    serial,
    "offline package planner",
    E2E_TIMING.bulkOperationMs,
    (state) => state?.page === "OfflinePackages",
  );
  recordStep(result, "offline package planner visible");

  if (!syncAllAvailablePackages) {
    for (const regionId of OFFLINE_REGION_IDS) {
      if (regionId === "nw") continue;
      const tag = `parity:offline-region:${regionId}:toggle`;
      await scrollUntilTag(serial, tag, 6);
      const before = queryExactAndroidNode(serial, tag);
      const selected = before?.selected === "true" || before?.checked === "true";
      if (selected) {
        await nativeTransition(result, `offline region ${regionId} deselected`, {
          ready: async () => {
            const readyNode = queryExactAndroidNode(serial, tag);
            return readyNode &&
              (readyNode.selected === "true" || readyNode.checked === "true")
              ? readyNode
              : null;
          },
          act: async (readyNode) => activateAndroidNode(serial, readyNode),
          complete: async () => {
            const after = queryExactAndroidNode(serial, tag);
            return after && after.selected !== "true" && after.checked !== "true"
              ? after
              : null;
          },
        });
      }
    }
  }

  await nativeTransition(result, "offline package sync requested", {
    ready: async () => {
      const syncButton = queryOfflineSyncButton(serial);
      return queriedOfflineSyncIsIdle(syncButton) ? syncButton : null;
    },
    act: async (readyNode) => activateAndroidNode(serial, readyNode),
    complete: async () => {
      const startup = queryAndroidStartupProjection(serial);
      if (startup?.page !== "OfflinePackages") return startup;
      const syncButton = queryOfflineSyncButton(serial);
      return syncButton && !queriedOfflineSyncIsIdle(syncButton) ? syncButton : null;
    },
    readyTimeoutMs: E2E_TIMING.bulkOperationMs,
  });
  recordStep(result, "offline package sync requested", "region nw");
  startup = await observeAndroidStartupState(
    serial,
    "runtime loaded after offline package sync",
    E2E_TIMING.offlineSyncMs,
    (state) => state?.ready === "true",
  );
  recordStep(result, "offline package sync completed", "runtime loaded");

  if (await acceptDisclaimerIfPresent(serial, { keepIntroduction })) {
    recordStep(result, "disclaimer accepted");
  }
  startup = await observeAndroidStartupState(serial, "current runtime page after package setup");
  if (startup?.page === "OfflinePackages" && startup?.ready === "true") {
    const driver = nativeSemanticDriver(serial);
    await nativeTransition(result, "offline package page dismissed", {
      ready: async () => queryExactAndroidNode(serial, "parity:button:HOME", true),
      act: async (readyNode) => activateAndroidNode(serial, readyNode),
      complete: async () => driver.readPage("home"),
    });
    recordStep(result, "offline package page dismissed", "Home page visible");
  }
  await waitFor(
    () => queryAndroidRuntimeReadyForJourney(serial),
    E2E_TIMING.startupMs,
    "runtime available after offline package sync",
  );
  recordStep(result, "offline packages ready", "runtime available");
}

async function waitForRuntime(serial, result) {
  await waitFor(
    () => queryAndroidRuntimeReadyForJourney(serial),
    E2E_TIMING.startupMs,
    "runtime UI ready",
  );
  await waitForAndroidInteractiveRuntime(serial);
  recordStep(result, "runtime UI ready");
}

async function launchInteractiveAndroidApp(serial, launch) {
  await restartAndroidAfterPersistence({
    readStartup: () => queryAndroidStartupProjection(serial),
    readPersistence: () => {
      const node = queryAndroidExactProjection(serial, LOCAL_PERSISTENCE_PROJECTION)[0];
      return persistenceReceiptFromNode(node);
    },
    restart: launch,
    waitForInteractive: (options) => waitForAndroidInteractiveRuntime(serial, E2E_TIMING.startupMs, options),
    waitForObservation: (intervalMs) => waitForAndroidSemanticEvent(serial, intervalMs),
  });
}

async function ensurePlanPage(serial, result) {
  await waitFor(
    () => queryAndroidRuntimeReadyForJourney(serial),
    E2E_TIMING.localReadyMs,
    "runtime available before opening flight plan",
  );
  await nativeSemanticDriver(serial).openPage("flight_plan");
  recordStep(result, "plan page visible");
}

function routeDestination(route) {
  const tokens = route.trim().split(/\s+/).filter(Boolean);
  return tokens[tokens.length - 1] ?? "";
}

function routeInputText(xml) {
  const input = findNode(xml, (node) => hasAndroidTag(node, "parity:plan-append-route-input"));
  if (!input) return "";
  return ((input.text ?? "") || androidNodeLabel(xml, input)).replace(/\s+/g, " ").trim();
}

async function fillRouteInput(serial, result, route) {
  const driver = nativeSemanticDriver(serial);
  await editSemanticText(
    driver,
    `enter route ${route}`,
    "plan-append-route-input",
    route,
    {},
    { transition: (description, contract) => nativeTransition(result, description, contract) },
  );
}

async function appendRoute(serial, result, route, assertionId = "flightPlan.routeCommitted") {
  await fillRouteInput(serial, result, route);
  const driver = nativeSemanticDriver(serial);
  const destination = routeDestination(route);
  const shortDestination = destination.replace(/^K(?=[A-Z]{3}$)/, "");
  await nativeTransition(result, `route ${route} committed to flight plan`, {
    ready: async () => {
      const input = await driver.readElement("plan-append-route-input");
      return input?.focused && input.text === route ? input : null;
    },
    act: async (readyInput) => driver.submit("plan-append-route-input", readyInput),
    complete: async () => {
      const planRows = queryAndroidSemanticNodes(serial, "parity:plan-row:", { prefix: true });
      return planRows.length >= 2 &&
        planRows.some(node => node.text.includes(destination) || node.text.includes(shortDestination));
    },
  });
  if (assertionId) recordCheck(result, assertionId, true, route);
}

async function activateDestinationLeg(serial, result, route) {
  const driver = nativeSemanticDriver(serial);
  const destination = routeDestination(route);
  const shortDestination = destination.replace(/^K(?=[A-Z]{3}$)/, "");
  let targetUid = null;
  await nativeTransition(result, `destination row opened ${destination}`, {
    ready: async () => {
      return queryAndroidSemanticNodes(serial, "parity:plan-row:", { prefix: true })
        .find((node) => {
          const label = node.text;
          return label.includes(destination) || label.includes(shortDestination);
        }) ?? null;
    },
    act: async (readyNode) => {
      targetUid = androidTag(readyNode).slice("parity:plan-row:".length);
      await activateAndroidNode(serial, readyNode);
    },
    complete: () => driver.readAction("activate_leg"),
  });
  await nativeTransition(result, `destination leg activated ${destination}`, {
    ready: () => driver.readAction("activate_leg"),
    act: (readyAction) => driver.performAction("activate_leg", readyAction),
    complete: async () => ({
      menu: await driver.readElement("plan-row-tray-scrim"),
      guidance: await driver.readProjection("parity:plan-state:"),
    }),
    completionSatisfied: state => !state.menu && state.guidance.some(node =>
      !node.id.includes(":from:none:to:") && node.id.endsWith(`:to:${targetUid}`)),
  });
}

async function ensureChartPage(serial, result) {
  await waitFor(
    () => queryAndroidRuntimeReadyForJourney(serial),
    E2E_TIMING.localReadyMs,
    "runtime available before opening chart",
  );
  await nativeSemanticDriver(serial).openPage("map");
  recordStep(result, "chart page visible");
}

async function centerChartOnDestination(serial, result, route) {
  const destination = routeDestination(route);
  if (!destination) return;
  const driver = nativeSemanticDriver(serial);
  await editSemanticText(
    driver,
    `enter chart destination ${destination}`,
    "chart-search-input",
    destination,
    {},
    { transition: (description, contract) => nativeTransition(result, description, contract) },
  );
  let evidence = null;
  await nativeTransition(result, `chart centered on destination ${destination}`, {
    ready: () => driver.readAction(`chart-search-suggestion-${destination}`),
    act: async (readyElement) => driver.performAction(
      `chart-search-suggestion-${destination}`,
      readyElement,
    ),
    complete: async () => {
      evidence = destinationCenterProjectionEvidence(
        await driver.readProjection("parity:map-selection-state:"),
        destination,
      );
      return evidence.matched ? evidence : null;
    },
    responseTimeoutMs: E2E_TIMING.userTransitionDeadlineMs,
  });
  await dismissMapSelection(serial, result, driver);
  await observeUntil(
    "map semantics visible after destination search",
    () => driver.readElement("map-surface"),
    { waitForNextProbe: driver.waitForObservation.bind(driver) },
  );
  recordStep(result, "chart centered on destination", `${destination}, ${evidence.probeTag}`);
}

async function inspectAirportFromChartSearch(serial, result, airportId) {
  const driver = nativeSemanticDriver(serial);
  await editSemanticText(
    driver,
    `enter chart airport ${airportId}`,
    "chart-search-input",
    airportId,
    {},
    { transition: (description, contract) => nativeTransition(result, description, contract) },
  );
  let evidence = null;
  await nativeTransition(result, `airport inspector opened for ${airportId}`, {
    ready: () => driver.readAction(`chart-search-suggestion-${airportId}`),
    act: async (readyElement) => driver.performAction(
      `chart-search-suggestion-${airportId}`,
      readyElement,
    ),
    complete: async () => {
      evidence = destinationCenterProjectionEvidence(
        await driver.readProjection("parity:map-selection-state:"),
        airportId,
      );
      return evidence.matched ? evidence : null;
    },
    responseTimeoutMs: E2E_TIMING.userTransitionDeadlineMs,
  });
  recordStep(result, "airport inspector opened", `${airportId}, ${evidence.probeTag}`);
}

async function dismissMapSelection(serial, result, driver = nativeSemanticDriver(serial)) {
  const selectionState = async () =>
    (await driver.readProjection("parity:map-selection-state:"))[0]?.state ?? "";
  await nativeTransition(result, "map inspector dismissed", {
    ready: async () => {
      if ((await selectionState()).startsWith("selected:none:")) return null;
      if (androidImeShown(serial)) return null;
      return driver.readElement("map-selection-tray");
    },
    act: async (_readySelection) => pressKey(serial, "KEYCODE_BACK"),
    complete: async () => (await selectionState()).startsWith("selected:none:"),
  });
}

async function inspectRawTerrainSpot(serial, result) {
  const driver = nativeSemanticDriver(serial);
  let point = null;
  await nativeTransition(result, "raw SPOT inspector with terrain elevation", {
    ready: async () => {
      const surface = await driver.readElement("map-surface");
      if (!surface) return null;
      const candidate = await driver.findMapInspectionPoint(surface);
      return candidate ? { surface, candidate } : null;
    },
    act: async ({ surface, candidate }) => {
      point = candidate;
      return driver.activateMapInspection(candidate, surface);
    },
    complete: async () => {
      const tray = await driver.readElement("map-selection-tray");
      const spot = (await driver.readProjection("parity:map-selection-selected:SPOT"))[0];
      return tray && spot && /(?:^| · )Elev -?\d+(?:$| · )/.test(spot.text) ? spot : null;
    },
    responseTimeoutMs: E2E_TIMING.userTransitionDeadlineMs,
  });
  recordStep(
    result,
    "raw map SPOT inspector opened",
    `screen=${Math.round(point.screenX)},${Math.round(point.screenY)}`,
  );
  recordCheck(result, "inspector.rawSpotTerrainElevation", true, "numeric terrain elevation");
}

function parseRouteOverlayTag(tag) {
  const match = /^parity:flight-plan-route-overlay:segments:(\d+):visible:(\d+)$/.exec(tag);
  if (!match) return null;
  return {
    segments: Number(match[1]),
    visible: Number(match[2]),
  };
}

async function waitForRouteOverlay(serial, result) {
  let overlay = null;
  await waitFor(async () => {
    const node = (await nativeSemanticDriver(serial).readProjection(ROUTE_OVERLAY_PREFIX))[0];
    if (!node) return false;
    const parsed = parseRouteOverlayTag(node.id);
    if (!parsed) return false;
    overlay = {
      ...parsed,
      label: node.text,
      tag: node.id,
    };
    return parsed.segments > 0 && parsed.visible > 0;
  }, E2E_TIMING.resourceMs, "visible flight-plan route overlay");
  recordStep(result, "flight-plan route overlay visible", `${overlay.segments} segment(s), ${overlay.visible} visible`);
  recordCheck(result, "chart.flightPlanRouteRendered", true, overlay.tag);
}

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

function mapFollowOffsetPx(probe) {
  return Math.hypot(probe.ownshipX - probe.centerX, probe.ownshipY - probe.centerY);
}

function describeMapFollowProbe(probe) {
  if (!probe) return "<none>";
  return `following=${probe.following} offset=${mapFollowOffsetPx(probe).toFixed(0)}px zoom=${probe.zoomCenti} tag=${probe.tag}`;
}

function queryMapFollowProbe(serial) {
  const node = nativeSemanticDriver(serial).readScalarProjection(MAP_FOLLOW_PREFIX)[0] ?? null;
  const state = node?.["state-description"];
  return state ? parseMapFollowTag(`${MAP_FOLLOW_PREFIX}${state}`) : null;
}

async function waitForMapFollowProbe(serial, predicate, timeoutMs, message) {
  return (await observeUntil(message, async () => {
    const probe = queryMapFollowProbe(serial);
    return probe !== null && predicate(probe) ? probe : null;
  }, { timeoutMs, intervalMs: E2E_TIMING.pollIntervalMs })).value;
}

async function ensureBadAutopilotDebugFlag(serial, result) {
  const driver = nativeSemanticDriver(serial);
  await driver.openPage("settings");
  const sectionId = "settings-section-debug_diagnostics";
  let section = await driver.revealElement(sectionId);
  if (!section) {
    throwWithUi(serial, "Debug Diagnostics settings section is not visible");
  }
  if (section.expanded !== true) {
    await nativeTransition(result, "Debug Diagnostics section opened", {
      ready: () => driver.readAction(sectionId),
      act: (readySection) => driver.performAction(sectionId, readySection),
      complete: () => driver.readElement(sectionId),
      completionSatisfied: section => section?.expanded === true,
    });
  }
  const toggleId = "settings-toggle-debug_bad_autopilot";
  let checkbox = await driver.revealElement(toggleId);
  if (!checkbox) {
    throwWithUi(serial, "Bad Autopilot debug flag is not visible");
  }
  if (checkbox.checked !== true) {
    await nativeTransition(result, "Bad Autopilot debug flag enabled", {
      ready: () => driver.readAction(toggleId),
      act: (readyToggle) => driver.performAction(toggleId, readyToggle),
      complete: () => driver.readElement(toggleId),
      completionSatisfied: checkbox => checkbox?.checked === true,
    });
  }
  await driver.openPage("map");
  recordStep(result, "Bad Autopilot debug source enabled");
}

async function openBadAutopilotSourceTray(driver, result, description, requireOption = false) {
  return nativeTransition(result, description, {
    ready: () => driver.readAction("ownship-source-button"),
    act: (readyLauncher) => driver.openChooser("ownship-source-button", readyLauncher),
    complete: async () => {
      const option = await driver.readOption("ownship-source-button", "__bad_autopilot__");
      if (option) return option;
      if (requireOption) return null;
      return driver.readOption("ownship-source-button", "__direct_situation__");
    },
  });
}

async function dismissOwnshipSourceTray(serial, result) {
  const driver = nativeSemanticDriver(serial);
  await nativeTransition(result, "ownship source tray dismissed", {
    ready: () => driver.readOption("ownship-source-button", "__direct_situation__"),
    act: (_readyTray) => driver.back(),
    complete: async () => {
      if (await driver.readOption("ownship-source-button", "__direct_situation__")) {
        return null;
      }
      return driver.readAction("ownship-source-button");
    },
  });
}

async function ensureBadAutopilotAvailable(serial, result) {
  const driver = nativeSemanticDriver(serial);
  await openBadAutopilotSourceTray(driver, result, "ownship source tray opened");
  if (await driver.readOption("ownship-source-button", "__bad_autopilot__")) {
    await dismissOwnshipSourceTray(serial, result);
    recordStep(result, "Bad Autopilot source available");
    return;
  }
  await dismissOwnshipSourceTray(serial, result);
  await ensureBadAutopilotDebugFlag(serial, result);
  await openBadAutopilotSourceTray(
    driver,
    result,
    "Bad Autopilot source available after enabling debug flag",
    true,
  );
  await dismissOwnshipSourceTray(serial, result);
  recordStep(result, "Bad Autopilot source available");
}

async function selectBadAutopilotSource(serial, result) {
  const driver = nativeSemanticDriver(serial);
  await openBadAutopilotSourceTray(
    driver,
    result,
    "ownship source tray opened for selection",
    true,
  );
  await nativeTransition(result, "Bad Autopilot ownship selected", {
    ready: () => driver.readOption("ownship-source-button", "__bad_autopilot__"),
    act: (readyOption) => driver.selectOption(
      "ownship-source-button",
      "__bad_autopilot__",
      readyOption,
    ),
    complete: async () => queryMapFollowProbe(serial),
    responseTimeoutMs: E2E_TIMING.userTransitionDeadlineMs,
  });
}

function cropPlateSurface(rect) {
  return {
    left: Math.round(rect.left + rect.width * 0.22),
    top: Math.round(rect.top + rect.height * 0.20),
    right: Math.round(rect.right - rect.width * 0.22),
    bottom: Math.round(rect.bottom - rect.height * 0.12),
  };
}

function analyzePngCrop(pngBytes, crop) {
  const tmpDir = mkdtempSync(join(tmpdir(), "aerobag-e2e-plate-"));
  const pngPath = join(tmpDir, "screen.png");
  try {
    writeFileSync(pngPath, pngBytes);
    const script = `
from PIL import Image
import json
import math
import sys

path = sys.argv[1]
crop = json.loads(sys.argv[2])
image = Image.open(path).convert("RGB")
left = max(0, min(image.width, int(crop["left"])))
top = max(0, min(image.height, int(crop["top"])))
right = max(left + 1, min(image.width, int(crop["right"])))
bottom = max(top + 1, min(image.height, int(crop["bottom"])))
region = image.crop((left, top, right, bottom))
pixels = list(region.getdata())
step = max(1, len(pixels) // 50000)
sample = pixels[::step]
lumas = [0.2126 * r + 0.7152 * g + 0.0722 * b for (r, g, b) in sample]
mean = sum(lumas) / len(lumas)
variance = sum((value - mean) ** 2 for value in lumas) / len(lumas)
bright = sum(1 for value in lumas if value >= 220.0) / len(lumas)
dark = sum(1 for value in lumas if value <= 80.0) / len(lumas)
quantized = len({(r // 16, g // 16, b // 16) for (r, g, b) in sample})
print(json.dumps({
    "crop": {"left": left, "top": top, "right": right, "bottom": bottom},
    "sampleCount": len(sample),
    "lumaMean": mean,
    "lumaStdDev": math.sqrt(variance),
    "brightRatio": bright,
    "darkRatio": dark,
    "quantizedColorCount": quantized,
}))
`;
    const res = spawnSync("python3", ["-c", script, pngPath, JSON.stringify(crop)], {
      encoding: "utf8",
      timeout: 20000,
    });
    if (res.status !== 0) {
      throw new Error(`screenshot analysis failed: ${res.stderr || res.stdout}`);
    }
    return JSON.parse(res.stdout);
  } finally {
    rmSync(tmpDir, { recursive: true, force: true });
  }
}

function plateImageIsVisiblyPainted(stats) {
  return stats.brightRatio >= 0.10 && stats.lumaMean >= 170 && stats.lumaStdDev >= 18;
}

async function waitForPlateImagePainted(serial, result) {
  let lastStats = null;
  let lastCrop = null;
  await waitFor(() => {
    const surface = queryExactAndroidNode(serial, PLATE_SURFACE_TAG);
    if (!surface) return false;
    lastCrop = cropPlateSurface(rectOfBounds(surface.bounds));
    lastStats = analyzePngCrop(screencapPng(serial), lastCrop);
    return plateImageIsVisiblyPainted(lastStats);
  }, E2E_TIMING.resourceMs, "plate image visibly painted on first open", E2E_TIMING.resourcePollIntervalMs).catch((error) => {
    throw new Error(`${error.message}; lastCrop=${JSON.stringify(lastCrop)}; lastStats=${JSON.stringify(lastStats)}`);
  });
  recordStep(
    result,
    "plate image visibly painted",
    `mean=${lastStats.lumaMean.toFixed(1)} stdev=${lastStats.lumaStdDev.toFixed(1)} bright=${lastStats.brightRatio.toFixed(3)}`,
  );
  recordCheck(result, "plate.firstOpenVisiblyPainted", true, JSON.stringify(lastStats));
}

function labelContainsWords(label, expected) {
  const haystack = label.toUpperCase();
  return expected.toUpperCase().split(/[^A-Z0-9]+/).filter(Boolean)
    .every((word) => haystack.includes(word));
}

async function openPlateFromAirportInspector(serial, result, airportId, expectedLabel) {
  await inspectAirportFromChartSearch(serial, result, airportId);

  const driver = nativeSemanticDriver(serial);
  await nativeTransition(result, `plate folder opened for ${airportId}`, {
    ready: () => driver.readAction("plates"),
    act: ready => driver.performAction("plates", ready),
    complete: async () => {
      const candidate = queryAndroidSemanticNodes(serial, PLATE_FOLDER_TILE_PREFIX, { prefix: true })
        .find(node => node.visible === "true" && node.enabled === "true");
      return candidate ? driver.readAction(androidTag(candidate)) : null;
    },
  });
  recordStep(result, "plate folder opened", airportId);

  const tile = await findNodeByScrolling(
    serial,
    (node) => androidTag(node).startsWith(PLATE_FOLDER_TILE_PREFIX) &&
      labelContainsWords(androidTag(node), expectedLabel),
    12,
  );
  if (!tile) throwWithUi(serial, `plate folder does not contain ${expectedLabel}`);
  const tileTag = androidTag(tile);
  await nativeTransition(result, `fixture plate opened ${expectedLabel}`, {
    ready: async () => queryExactAndroidNode(serial, tileTag, true),
    act: async (readyNode) => activateAndroidNode(serial, readyNode),
    complete: async () => queryExactAndroidNode(serial, PLATE_SURFACE_TAG),
  });
  recordStep(result, "fixture plate opened", tileTag.slice(PLATE_FOLDER_TILE_PREFIX.length));
}

async function ensureMapFollowEngaged(serial, result) {
  let probe = await waitForMapFollowProbe(
    serial,
    () => true,
    E2E_TIMING.localReadyMs,
    "map-follow probe visible",
  );
  if (!probe.following) {
    probe = await nativeTransition(result, "CTR follow engaged", {
      ready: async () => queryExactAndroidNode(serial, "parity:center-here-button"),
      act: async (readyNode) => activateAndroidNode(serial, readyNode),
      complete: async () => {
        const nextProbe = queryMapFollowProbe(serial);
        return nextProbe?.following ? nextProbe : null;
      },
    });
  }
  await waitForMapFollowProbe(
    serial,
    (nextProbe) => nextProbe.following && mapFollowOffsetPx(nextProbe) <= 120,
    E2E_TIMING.userTransitionDeadlineMs,
    "CTR follow centered on ownship",
  );
  recordStep(result, "CTR follow engaged");
}

async function disengageMapFollowForRouteVisibility(serial, result) {
  const initialProbe = queryMapFollowProbe(serial);
  if (!initialProbe) {
    recordStep(result, "CTR follow unavailable; already disengaged");
    return;
  }
  const probe = initialProbe;
  if (!probe.following) return;
  await nativeTransition(result, "CTR follow disengaged", {
    ready: async () => queryExactAndroidNode(serial, "parity:center-here-button"),
    act: async (readyNode) => activateAndroidNode(serial, readyNode),
    complete: async () => {
      const nextProbe = queryMapFollowProbe(serial);
      return nextProbe && !nextProbe.following ? nextProbe : null;
    },
  });
  recordStep(result, "CTR follow disengaged for route visibility");
}

async function prepareRouteViewportForRotations(serial, result, route, expectedSignature) {
  await ensureChartPage(serial, result);
  await disengageMapFollowForRouteVisibility(serial, result);
  await centerChartOnDestination(serial, result, route);
  await waitForRouteOverlay(serial, result);
  await ensurePlanPage(serial, result);
  await waitForPlanSignature(serial, expectedSignature, E2E_TIMING.localReadyMs);
}

async function dragMapWhileFollowing(serial, result) {
  const driver = nativeSemanticDriver(serial);
  const readiness = [];
  result.diagnostics.map_readiness = readiness;
  let probe = null;
  try {
    probe = await nativeTransition(result, "map drag keeps CTR engaged with an offset ownship", {
      ready: async () => {
        const started = performance.now();
        const { surface, point, followTag } = await driver.readMapInteractionSnapshot();
        const following = parseMapFollowTag(followTag)?.following;
        readiness.push({
          snapshot_ms: Math.round(performance.now() - started),
          following, bounds: surface?.bounds, point,
        });
        if (readiness.length > 8) readiness.shift();
        return following && point ? { surface, point } : null;
      },
      diagnose: () => readiness,
      act: async ({ surface, point }) => {
        // Follow coordinates are viewport-local and can lie behind instrument
        // cells. Use an exposed point in actual screen geometry, as taps do.
        const bounds = rectOfBounds(surface.bounds);
        const end = clampDragEndpoint(
          { x: point.screenX, y: point.screenY }, { x: 240, y: 0 },
          { x: bounds.left + 8, y: bounds.top + 8 },
          { x: bounds.right - 8, y: bounds.bottom - 8 },
        );
        await swipe(serial, point.screenX, point.screenY, end.x, end.y, 650);
      },
      complete: async () => {
        const nextProbe = queryMapFollowProbe(serial);
        return nextProbe?.following && mapFollowOffsetPx(nextProbe) >= 80 ? nextProbe : null;
      },
      responseTimeoutMs: E2E_TIMING.userTransitionDeadlineMs,
    });
  } catch (error) {
    try {
      probe = queryMapFollowProbe(serial);
      error.message += `; lastProbe=${describeMapFollowProbe(probe)}`;
    } catch (diagnosticError) {
      error.message += `; lastProbe unavailable: ${diagnosticError.message}`;
    }
    error.nativeResult = result;
    throw error;
  }
  recordStep(result, "map gesture readiness", readiness.map((sample) => `${sample.snapshot_ms}ms`).join(", "));
  const stable = await assertConditionRemains(
    "CTR offset remains stable after drag",
    async () => queryMapFollowProbe(serial),
    (nextProbe) => Boolean(nextProbe?.following && mapFollowOffsetPx(nextProbe) >= 80),
    {
      durationMs: E2E_TIMING.stabilityMs,
      intervalMs: E2E_TIMING.stabilityPollIntervalMs,
    },
  );
  const settled = queryMapFollowProbe(serial);
  const settledOffset = mapFollowOffsetPx(settled);
  recordCheck(
    result,
    "chart.ctrDragKeepsOwnshipOffset",
    settledOffset >= 80,
    `offset=${settledOffset.toFixed(0)}px samples=${stable.samples} tag=${settled.tag}`,
  );
}

async function zoomMapOneStepWhileFollowing(serial, result, direction) {
  const before = await waitForMapFollowProbe(
    serial,
    (probe) => probe.following && mapFollowOffsetPx(probe) >= 80,
    E2E_TIMING.localReadyMs,
    `map-follow offset before ${direction} zoom`,
  );
  const key = direction === "in" ? "KEYCODE_PLUS" : "KEYCODE_MINUS";
  const changed = await nativeTransition(result, `map zoom ${direction} keeps CTR engaged`, {
    ready: async () => queryMapFollowProbe(serial),
    act: async (_readyProbe) => pressKey(serial, key),
    complete: async () => {
      const probe = queryMapFollowProbe(serial);
      const changedInDirection = direction === "in"
        ? probe?.zoomCenti > before.zoomCenti
        : probe?.zoomCenti < before.zoomCenti;
      return probe?.following && changedInDirection && mapFollowOffsetPx(probe) >= 80 ? probe : null;
    },
    responseTimeoutMs: E2E_TIMING.userTransitionDeadlineMs,
  });
  return changed;
}

async function zoomMapWhileFollowing(serial, result, { assertStable = false } = {}) {
  const before = queryMapFollowProbe(serial);
  await zoomMapOneStepWhileFollowing(serial, result, "in");
  const settled = await zoomMapOneStepWhileFollowing(serial, result, "in");
  if (assertStable) {
    await assertConditionRemains(
      "CTR offset remains stable after zoom",
      async () => queryMapFollowProbe(serial),
      (probe) => Boolean(
        probe?.following &&
        mapFollowOffsetPx(probe) >= 80 &&
        probe.zoomCenti >= settled.zoomCenti
      ),
      {
        durationMs: E2E_TIMING.stabilityMs,
        intervalMs: E2E_TIMING.stabilityPollIntervalMs,
      },
    );
  }
  const settledOffset = mapFollowOffsetPx(settled);
  recordCheck(result, "chart.ctrZoomKeepsFollowing", settled.following, settled.tag);
  recordCheck(
    result,
    "chart.ctrZoomKeepsOwnshipOffset",
    settledOffset >= 80,
    `offset=${settledOffset.toFixed(0)}px tag=${settled.tag}`,
  );
  recordStep(result, "map zoom preserved CTR offset", `${before.zoomCenti} -> ${settled.zoomCenti}`);
}

function queryLayerToggleNode(driver, layerId) {
  return driver.readOption("layers-button", layerId);
}

function layerToggleIsOn(node) {
  return node?.selected === true;
}

async function openLayersTray(serial, result) {
  const driver = nativeSemanticDriver(serial);
  const visibleState = (await observeUntil(
    "Layers tray state",
    async () => {
      const toggle = await queryLayerToggleNode(driver, "terrain_warning");
      if (toggle) return { open: true, node: toggle };
      const launcher = await driver.readElement("layers-button");
      return launcher ? { open: false, node: launcher } : null;
    },
    { waitForNextProbe: driver.waitForObservation.bind(driver) },
  )).value;
  if (!visibleState.open) {
    await nativeTransition(result, "Layers tray opened", {
      ready: () => driver.readAction("layers-button"),
      act: async (readyNode) => driver.performAction("layers-button", readyNode),
      complete: () => queryLayerToggleNode(driver, "terrain_warning"),
      waitForObservation: driver.waitForObservation.bind(driver),
    });
  } else {
    recordStep(result, "Layers tray opened");
  }
  return queryLayerToggleNode(driver, "terrain_warning");
}

function rejectedLayerCommandCount(serial) {
  const logcat = adb(serial, ["logcat", "-d", "-v", "brief", "-s", "AerobagSessionCommand"]);
  if (!logcat.includes("session snapshot requires nav-kv resources in non-paged API")) return 0;
  return (logcat.match(/recovered rejected session command command=setMapLayerVisibility/g) ?? []).length;
}

function captureLayerToggleRegressionScreenshot(serial, result) {
  mkdirSync(E2E_ARTIFACT_DIR, { recursive: true });
  const screenshotPath = join(E2E_ARTIFACT_DIR, "android-layer-toggle-navdb-regression.png");
  writeFileSync(screenshotPath, screencapPng(serial));
  result.diagnostics.screenshot = screenshotPath;
  recordStep(result, "layer-toggle regression screenshot captured", screenshotPath);
  return screenshotPath;
}

async function runLayerToggleNavDbRegression(args) {
  const { serial, route } = args;
  const result = args.result ?? createTestResult("android.layer-toggle-navdb-regression");
  adb(serial, ["logcat", "-c"]);
  await launchFreshAndroidApp(serial, {
    clearUiPrefs: true,
    clearCoreSettings: false,
    armLayerNavKvFault: true,
  });
  recordStep(result, "app launched", serial || "default adb device");
  recordStep(result, "nav-db faults armed for the next two layer commands");
  if (await acceptDisclaimerIfPresent(serial)) {
    recordStep(result, "disclaimer accepted");
  }
  await ensureOfflinePackagesReady(serial, result, args);
  await waitForRuntime(serial, result);
  await ensurePlanPage(serial, result);
  await appendRoute(serial, result, route);
  await ensurePlanPage(serial, result);
  await activateDestinationLeg(serial, result, route);
  await ensureChartPage(serial, result);
  await centerChartOnDestination(serial, result, route);
  await waitForRouteOverlay(serial, result);
  await ensureBadAutopilotAvailable(serial, result);
  await selectBadAutopilotSource(serial, result);

  const driver = nativeSemanticDriver(serial);
  let terrainToggle = await openLayersTray(serial, result);
  let nexradToggle = await queryLayerToggleNode(driver, "nexrad");
  recordCheck(result, "layers.terrainInitiallyOn", layerToggleIsOn(terrainToggle));
  recordCheck(result, "layers.nexradInitiallyOff", !layerToggleIsOn(nexradToggle));

  await nativeTransition(result, "Terrain disabled", {
    ready: async () => {
      const toggle = await queryLayerToggleNode(driver, "terrain_warning");
      return layerToggleIsOn(toggle) ? toggle : null;
    },
    act: (readyNode) => driver.selectOption("layers-button", "terrain_warning", readyNode),
    complete: async () => {
      const toggle = await queryLayerToggleNode(driver, "terrain_warning");
      return toggle && !layerToggleIsOn(toggle) ? toggle : null;
    },
  });
  recordCheck(result, "layers.terrainCommandAccepted", rejectedLayerCommandCount(serial) === 0);
  recordStep(result, "Terrain disabled without a session-command warning");

  terrainToggle = await openLayersTray(serial, result);
  recordCheck(result, "layers.terrainTurnedOff", !layerToggleIsOn(terrainToggle));
  await nativeTransition(result, "NEXRAD enabled", {
    ready: async () => {
      const toggle = await queryLayerToggleNode(driver, "nexrad");
      return toggle && !layerToggleIsOn(toggle) ? toggle : null;
    },
    act: (readyNode) => driver.selectOption("layers-button", "nexrad", readyNode),
    complete: async () => {
      const toggle = await queryLayerToggleNode(driver, "nexrad");
      return layerToggleIsOn(toggle) ? toggle : null;
    },
  });
  const screenshotPath = captureLayerToggleRegressionScreenshot(serial, result);
  recordCheck(result, "layers.nexradCommandAccepted", rejectedLayerCommandCount(serial) === 0, screenshotPath);
  recordStep(result, "NEXRAD enabled without a session-command warning");

  nexradToggle = await queryLayerToggleNode(driver, "nexrad");
  recordCheck(result, "layers.nexradTurnedOn", layerToggleIsOn(nexradToggle));
  result.status = "pass";
  result.finished_at = new Date().toISOString();
  return result;
}

async function runFlightPlanRouteSmoke(args) {
  const { serial, route } = args;
  const result = args.result ?? createTestResult("android.flight-plan-route-smoke");
  adb(serial, ["logcat", "-c"]);
  await launchFreshAndroidApp(serial, { clearUiPrefs: true, clearCoreSettings: false });
  recordStep(result, "app launched", serial || "default adb device");
  if (await acceptDisclaimerIfPresent(serial)) {
    recordStep(result, "disclaimer accepted");
  }
  await ensureOfflinePackagesReady(serial, result, args);
  await waitForRuntime(serial, result);
  await ensurePlanPage(serial, result);
  await appendRoute(serial, result, route);
  await ensureChartPage(serial, result);
  await centerChartOnDestination(serial, result, route);
  await waitForRouteOverlay(serial, result);
  result.status = "pass";
  result.finished_at = new Date().toISOString();
  return result;
}

function signaturesEqual(left, right) {
  return JSON.stringify(left) === JSON.stringify(right);
}

function planContentsEqual(left, right) {
  return left.rowCount === right.rowCount && JSON.stringify(left.rows) === JSON.stringify(right.rows);
}

async function waitForPlanSignature(serial, expected = null, timeoutMs = E2E_TIMING.localReadyMs) {
  let signature = null;
  await waitFor(() => {
    const nodes = queryAndroidSemanticNodes(serial, "parity:plan-", { prefix: true });
    if (!nodes.some(node => androidTag(node).startsWith("parity:plan-state:"))) return false;
    signature = renderedFlightPlanSignature(nodes);
    return expected === null || signaturesEqual(signature, expected);
  }, timeoutMs, expected === null ? "rendered flight-plan signature" : "preserved flight-plan signature");
  return signature;
}

function writeRotationArtifacts(result, transcript, beforeSignature, afterSignature, label) {
  mkdirSync(E2E_ARTIFACT_DIR, { recursive: true });
  const transcriptPath = join(E2E_ARTIFACT_DIR, `android-rotation-${label}-transcript.json`);
  const signaturesPath = join(E2E_ARTIFACT_DIR, `android-rotation-${label}-plan-signatures.json`);
  writeFileSync(transcriptPath, `${JSON.stringify(transcript, null, 2)}\n`);
  writeFileSync(signaturesPath, `${JSON.stringify({ before: beforeSignature, after: afterSignature }, null, 2)}\n`);
  result.diagnostics[`${label}RotationTranscript`] = transcriptPath;
  result.diagnostics[`${label}PlanSignatures`] = signaturesPath;
}

async function exerciseRetainedPlanAcrossRotations(
  serial,
  result,
  baselineSignature,
  transitionCount,
  transcript,
  label,
) {
  const originalRotation = saveAndroidRotationState(serial);
  const initialPid = currentAerobagPid(serial);
  recordCheck(result, "rotation.initialPidAvailable", initialPid !== null, String(initialPid));
  let finalSignature = baselineSignature;
  try {
    lockAndroidRotation(serial);
    for (let transition = 0; transition < transitionCount; transition += 1) {
      const orientation = transition % 2 === 0 ? "landscape" : "portrait";
      setAndroidRotation(serial, orientation);
      const bounds = await waitForAndroidOrientation(serial, orientation, E2E_TIMING.androidRecreationMs);
      const signature = await waitForPlanSignature(serial, baselineSignature, E2E_TIMING.androidRecreationMs);
      const pid = currentAerobagPid(serial);
      recordCheck(result, `rotation.${transition + 1}.pidStable`, pid === initialPid, `${initialPid} -> ${pid}`);
      await ensureChartPage(serial, result);
      await waitForRouteOverlay(serial, result);
      await ensurePlanPage(serial, result);
      finalSignature = await waitForPlanSignature(serial, baselineSignature, E2E_TIMING.localReadyMs);
      transcript.push({
        transition: transition + 1,
        orientation,
        bounds,
        pid,
        signature,
        navigationResponsive: true,
      });
      recordStep(result, "rotation retained active plan", `${transition + 1}/${transitionCount} ${orientation} ${bounds.width}x${bounds.height}`);
    }
  } finally {
    restoreAndroidRotationState(serial, originalRotation);
    writeRotationArtifacts(result, transcript, baselineSignature, finalSignature, label);
  }
  return finalSignature;
}

async function waitForLogcatMarker(serial, marker, timeoutMs = E2E_TIMING.resourceMs) {
  await waitFor(() => {
    const logcat = adb(serial, ["logcat", "-d", "-v", "brief"], { maxBuffer: 8 * 1024 * 1024 });
    return logcat.includes(marker);
  }, timeoutMs, `logcat marker ${marker}`);
}

function logcatMarkerCount(serial, marker) {
  const logcat = adb(serial, ["logcat", "-d", "-v", "brief"], { maxBuffer: 8 * 1024 * 1024 });
  return logcat.split(marker).length - 1;
}

async function verifyNotamsLoadedInUi(serial, result) {
  const driver = nativeSemanticDriver(serial);
  await driver.openPage("data_status");
  await waitFor(
    async () => (await driver.readProjection("data-status-row:")).length > 0,
    E2E_TIMING.localReadyMs,
    "Data Status rows",
    E2E_TIMING.pollIntervalMs,
  );

  const anyNotamNode = await findNodeByScrolling(serial,
    node => androidTag(node).startsWith("parity:data-status-row:live_feed:notams:severity:") && node.visible === "true", 12);
  if (!anyNotamNode) {
    throwWithUi(serial, "persisted NOTAM row is absent from Data Status");
  }

  let loadedNode = null;
  try {
    await waitFor(async () => {
      const visibleCard = queryAndroidSemanticNodes(serial, "parity:data-status-row:live_feed:notams:severity:", { prefix: true })
        .find(node => node.visible === "true");
      loadedNode = visibleCard && (await driver.readProjection("data-status-row:"))
        .find(node => node.id.startsWith("parity:data-status-row:live_feed:notams:") && !node.id.endsWith(":MISSING"));
      return Boolean(loadedNode);
    }, E2E_TIMING.resourceMs, "persisted NOTAM loaded row", E2E_TIMING.resourcePollIntervalMs);
  } catch (_error) {
    throwWithUi(serial, "persisted NOTAM did not appear loaded in Data Status");
  }
  recordStep(result, "persisted NOTAM visible in core status UI", loadedNode.id);
}

async function runPersistedLiveFeedRotationPhase(args, result, baselineSignature) {
  const { serial } = args;
  if (!ROTATION_LIVE_FEED_FIXTURE) {
    throw new Error("AEROBAG_ROTATION_LIVE_FEED_FIXTURE or AEROBAG_TEST_ARTIFACTS_ROOT is required");
  }
  seedAerobagPrivateFiles(serial, join(ROTATION_LIVE_FEED_FIXTURE, "files"));
  setAerobagPrivateSentinel(serial, LIVE_FEED_PROMOTION_SENTINEL, true);
  adb(serial, ["logcat", "-c"]);
  const pausedTranscript = [];
  const promotedTranscript = [];
  let initialPipelineStartCount = 0;
  try {
    await launchFreshAndroidApp(serial, { clearUiPrefs: false, clearCoreSettings: false });
    await waitForLogcatMarker(serial, LIVE_FEED_PROMOTION_PAUSE_MARKER);
    initialPipelineStartCount = logcatMarkerCount(serial, LIVE_FEED_PROMOTION_PAUSE_MARKER);
    adb(serial, ["logcat", "-c"]);
    recordStep(result, "persisted live-feed promotion paused at deterministic gate");
    await ensurePlanPage(serial, result);
    const restoredSignature = await waitForPlanSignature(serial, null, E2E_TIMING.localReadyMs);
    recordCheck(
      result,
      "rotation.liveFeedPhaseRouteRestored",
      planContentsEqual(restoredSignature, baselineSignature),
      JSON.stringify(restoredSignature),
    );
    await activateDestinationLeg(serial, result, ROTATION_ROUTE);
    const liveFeedBaselineSignature = await waitForPlanSignature(serial, null, E2E_TIMING.localReadyMs);
    recordCheck(
      result,
      "rotation.liveFeedPhaseActiveLegProjected",
      !liveFeedBaselineSignature.stateTag.includes(":from:none:to:") &&
        !liveFeedBaselineSignature.stateTag.endsWith(":to:none"),
      liveFeedBaselineSignature.stateTag,
    );
    await prepareRouteViewportForRotations(
      serial,
      result,
      ROTATION_ROUTE,
      liveFeedBaselineSignature,
    );
    await exerciseRetainedPlanAcrossRotations(
      serial,
      result,
      liveFeedBaselineSignature,
      2,
      pausedTranscript,
      "live-feed-paused",
    );
    setAerobagPrivateSentinel(serial, LIVE_FEED_PROMOTION_SENTINEL, false);
    await verifyNotamsLoadedInUi(serial, result);
    await ensurePlanPage(serial, result);
    await waitForPlanSignature(serial, liveFeedBaselineSignature, E2E_TIMING.localReadyMs);
    await prepareRouteViewportForRotations(
      serial,
      result,
      ROTATION_ROUTE,
      liveFeedBaselineSignature,
    );
    await exerciseRetainedPlanAcrossRotations(
      serial,
      result,
      liveFeedBaselineSignature,
      2,
      promotedTranscript,
      "live-feed-promoted",
    );
  } finally {
    setAerobagPrivateSentinel(serial, LIVE_FEED_PROMOTION_SENTINEL, false);
  }
  recordCheck(
    result,
    "rotation.liveFeedPipelineStartedOnce",
    initialPipelineStartCount === 1 && logcatMarkerCount(serial, LIVE_FEED_PROMOTION_PAUSE_MARKER) === 0,
    `initial marker count=${initialPipelineStartCount}; subsequent marker count=${logcatMarkerCount(serial, LIVE_FEED_PROMOTION_PAUSE_MARKER)}`,
  );
  await ensureChartPage(serial, result);
  await disengageMapFollowForRouteVisibility(serial, result);
  await centerChartOnDestination(serial, result, ROTATION_ROUTE);
  await waitForRouteOverlay(serial, result);
  const { logcat, evidence } = scanAerobagLogcat(serial);
  const logcatPath = join(E2E_ARTIFACT_DIR, "android-rotation-live-feed-logcat.txt");
  writeFileSync(logcatPath, logcat);
  result.diagnostics.liveFeedRotationLogcat = logcatPath;
  recordCheck(result, "rotation.liveFeedNoAerobagFatalEvidence", evidence.length === 0, evidence.join("\n"));
}

async function runRotationSessionRetentionRegression(args) {
  const { serial } = args;
  const route = ROTATION_ROUTE;
  const result = args.result ?? createTestResult("android.rotation-session-retention-regression");
  const transcript = [];
  clearAerobagPersistedLiveFeeds(serial);
  adb(serial, ["logcat", "-c"]);
  await launchFreshAndroidApp(serial, { clearUiPrefs: true, clearCoreSettings: true });
  recordStep(result, "app launched", serial || "default adb device");
  if (await acceptDisclaimerIfPresent(serial)) recordStep(result, "disclaimer accepted");
  await ensureOfflinePackagesReady(serial, result, args);
  await waitForRuntime(serial, result);
  await ensurePlanPage(serial, result);
  await appendRoute(serial, result, route);
  await ensurePlanPage(serial, result);
  await activateDestinationLeg(serial, result, route);
  await ensureChartPage(serial, result);
  await centerChartOnDestination(serial, result, route);
  await waitForRouteOverlay(serial, result);
  await ensurePlanPage(serial, result);
  const baselineSignature = await waitForPlanSignature(serial);
  recordCheck(
    result,
    "rotation.planHasExactRoute",
    baselineSignature.rowCount === 4 &&
      baselineSignature.rows.map((row) => row.label).join(" ") === ROTATION_ROUTE,
    JSON.stringify(baselineSignature),
  );
  recordCheck(
    result,
    "rotation.activeLegProjected",
    !baselineSignature.stateTag.includes(":from:none:to:") &&
      !baselineSignature.stateTag.endsWith(":to:none"),
    baselineSignature.stateTag,
  );

  adb(serial, ["logcat", "-c"]);
  await exerciseRetainedPlanAcrossRotations(
    serial,
    result,
    baselineSignature,
    6,
    transcript,
    "plan",
  );
  await ensureChartPage(serial, result);
  await waitForRouteOverlay(serial, result);
  const { logcat, evidence } = scanAerobagLogcat(serial);
  const logcatPath = join(E2E_ARTIFACT_DIR, "android-rotation-logcat.txt");
  writeFileSync(logcatPath, logcat);
  result.diagnostics.rotationLogcat = logcatPath;
  recordCheck(result, "rotation.noAerobagFatalEvidence", evidence.length === 0, evidence.join("\n"));
  await runPersistedLiveFeedRotationPhase(args, result, baselineSignature);
  result.status = "pass";
  result.finished_at = new Date().toISOString();
  return result;
}

async function runMapFollowCtrGestureSmoke(args) {
  const { serial } = args;
  const route = CTR_STRESS_ROUTE;
  const result = args.result ?? createTestResult("android.map-follow-ctr-gesture-smoke");
  adb(serial, ["logcat", "-c"]);
  await launchFreshAndroidApp(serial, { clearUiPrefs: true, clearCoreSettings: false });
  recordStep(result, "app launched", serial || "default adb device");
  if (await acceptDisclaimerIfPresent(serial)) {
    recordStep(result, "disclaimer accepted");
  }
  await ensureOfflinePackagesReady(serial, result, args);
  await waitForRuntime(serial, result);
  await ensurePlanPage(serial, result);
  await appendRoute(serial, result, route);
  await ensurePlanPage(serial, result);
  await activateDestinationLeg(serial, result, route);
  await ensureChartPage(serial, result);
  await centerChartOnDestination(serial, result, route);
  await waitForRouteOverlay(serial, result);
  await ensureBadAutopilotAvailable(serial, result);
  await selectBadAutopilotSource(serial, result);
  await ensureMapFollowEngaged(serial, result);
  await dragMapWhileFollowing(serial, result);
  for (let cycle = 1; cycle <= 8; cycle += 1) {
    await zoomMapWhileFollowing(serial, result, { assertStable: cycle === 1 || cycle === 8 });
    recordStep(result, "CTR zoom stress cycle", String(cycle));
    await zoomMapOneStepWhileFollowing(serial, result, "out");
    await zoomMapOneStepWhileFollowing(serial, result, "out");
  }
  result.status = "pass";
  result.finished_at = new Date().toISOString();
  return result;
}

async function runPlateFirstRenderSmoke(args) {
  const { serial } = args;
  if (!args.androidSmokeFixture) {
    throw new Error("android.plate-first-render-smoke requires --android-smoke-fixture");
  }
  const fixture = loadAndroidSmokeFixture(args.androidSmokeFixture);
  const plateCapability = fixture.capabilities.plate.georeferenced;
  const result = args.result ?? createTestResult("android.plate-first-render-smoke");
  // The Google ATD image is required for raster rendering, but its GNSS service
  // can deadlock system_server. Plates do not depend on location.
  adb(serial, ["shell", "cmd", "location", "set-location-enabled", "false"]);
  adb(serial, ["logcat", "-c"]);
  await launchFreshAndroidApp(serial, { clearUiPrefs: true, clearCoreSettings: false });
  recordStep(result, "app launched", serial || "default adb device");
  if (await acceptDisclaimerIfPresent(serial)) {
    recordStep(result, "disclaimer accepted");
  }
  await ensureOfflinePackagesReady(serial, result, args);
  await waitForRuntime(serial, result);
  await ensureChartPage(serial, result);
  await openPlateFromAirportInspector(
    serial,
    result,
    plateCapability.airport_id,
    plateCapability.label_contains,
  );
  await waitForPlateImagePainted(serial, result);
  result.status = "pass";
  result.finished_at = new Date().toISOString();
  return result;
}

async function launchReleaseJourneyAndroidApp(args, fixture, options) {
  adbBestEffort(args.serial, ["shell", "am", "force-stop", "com.android.chrome"]);
  await launchFreshAndroidApp(args.serial, options);
  const initialViewport = fixture.capabilities.initial_viewport;
  if (args.serial?.startsWith("emulator-") && initialViewport) {
    adbBestEffort(args.serial, [
      "emu", "geo", "fix",
      String(initialViewport.longitude ?? initialViewport.lon),
      String(initialViewport.latitude ?? initialViewport.lat),
    ]);
  }
}

async function useAndroidFixtureClock(args, epochMs) {
  const { serial } = args;
  const previousAutoTime = adb(serial, ["shell", "settings", "get", "global", "auto_time"]).trim();
  adb(serial, ["reverse", `tcp:${args.packageSourceDevicePort}`, `tcp:${args.packageSourcePort}`]);
  const restoreNetwork = await useAndroidFixtureNetwork(serial, `http://127.0.0.1:${args.packageSourceDevicePort}`);
  const restore = async () => {
    adbBestEffort(serial, [
      "shell", "settings", "put", "global", "auto_time",
      previousAutoTime === "0" ? "0" : "1",
    ]);
    await restoreNetwork();
  };
  try {
    adb(serial, ["shell", "settings", "put", "global", "auto_time", "0"]);
    await setAndroidWallClockAndWait(serial, epochMs);
    return restore;
  } catch (error) {
    return runWithAndroidCleanup(() => { throw error; }, restore);
  }
}

async function runSharedReleaseJourney(args, journey) {
  if (!args.releaseFixture) {
    throw new Error(`${journey.id} requires --release-fixture`);
  }
  const fixture = loadReleaseJourneyFixture(args.releaseFixture);
  const restoreClock = await useAndroidFixtureClock(
    args,
    androidJourneyEpochMs(journey.id, fixture.capabilities.reference_epoch_ms),
  );
  return runWithAndroidCleanup(async () => {
    const bootstrap = createTestResult(`${journey.id}.bootstrap`);
    await launchReleaseJourneyAndroidApp(
      args,
      fixture,
      { clearUiPrefs: true, clearCoreSettings: true },
    );
    await ensureOfflinePackagesReady(args.serial, bootstrap, { ...args, keepIntroduction: journey.id === "shared.guided-tour" });
    await waitForRuntime(args.serial, bootstrap);

    const driver = new AndroidSemanticJourneyDriver(args.serial, {
      resetApp: () => launchInteractiveAndroidApp(
        args.serial,
        () => launchReleaseJourneyAndroidApp(
          args,
          fixture,
          // Bootstrap already reset core state and accepted the mandatory
          // disclaimer. Preserve that agreement instead of manufacturing a
          // second fresh install while retained background runtimes are active.
          { clearUiPrefs: true, clearCoreSettings: false },
        ),
      ),
      reloadApp: ({ whileStopped } = {}) => launchInteractiveAndroidApp(
        args.serial,
        () => launchReleaseJourneyAndroidApp(
          args,
          fixture,
          { clearUiPrefs: false, clearCoreSettings: false, whileStopped },
        ),
      ),
      resetApplicationData: async () => {
        adb(args.serial, ["shell", "pm", "clear", "org.aerobag.app"]);
        await launchReleaseJourneyAndroidApp(
          args,
          fixture,
          { clearUiPrefs: false, clearCoreSettings: false },
        );
      },
    });
    const implementation = releaseJourneyImplementation(journey.id);
    if (!implementation) throw new Error(`${journey.id} has no implemented release journey`);
    const artifactDir = join(E2E_ARTIFACT_DIR, journey.id);
    try {
      return await executeReleaseJourney({
        journey,
        platform: "android",
        driver,
        fixture,
        fixtureOrigin: `http://127.0.0.1:${args.packageSourcePort}`,
        artifactDir,
      }, implementation);
    } catch (error) {
      if (error.journeyResult) {
        const diagnostics = captureAndroidFailureDiagnostics(args.serial, artifactDir, journey.id);
        error.journeyResult.artifacts.push(...diagnostics);
        persistJourneyResult(error.journeyResult, artifactDir);
      }
      throw error;
    }
  }, restoreClock);
}

async function runOfflineColdStart(args) {
  if (!args.releaseFixture) throw new Error("android.offline-cold-start requires --release-fixture");
  const fixture = loadReleaseJourneyFixture(args.releaseFixture);
  const restoreClock = await useAndroidFixtureClock(args, fixture.capabilities.reference_epoch_ms);
  const result = args.result ?? createTestResult("android.offline-cold-start");
  return runWithAndroidCleanup(async () => {
    await launchFreshAndroidApp(args.serial, { clearUiPrefs: true, clearCoreSettings: true });
    await ensureOfflinePackagesReady(args.serial, result, args);
    await waitForRuntime(args.serial, result);
    recordCheck(result, "offline.select", result.steps.some((step) =>
      step.name === "offline package sync requested" || step.name === "offline packages ready"));
    recordCheck(result, "offline.sync", queryAndroidRuntimeReadyForJourney(args.serial));

    const driver = new AndroidSemanticJourneyDriver(args.serial, {
      resetApp: () => launchInteractiveAndroidApp(
        args.serial,
        () => launchFreshAndroidApp(
          args.serial,
          { clearUiPrefs: true, clearCoreSettings: false },
        ),
      ),
      reloadApp: ({ whileStopped } = {}) => launchInteractiveAndroidApp(
        args.serial,
        () => launchFreshAndroidApp(
          args.serial,
          { clearUiPrefs: false, clearCoreSettings: false, whileStopped },
        ),
      ),
    });
    const georef = fixture.capabilities.plate.georeferenced;
    await driver.openPage("flight_plan");
    await appendRoute(args.serial, result, `KRNT ${georef.airport_id}`, null);
    await driver.openPage("home");
    const offlineDestination = await driver.readElement("home-button:OfflinePackages");
    recordCheck(result, "home.offline-packages", Boolean(offlineDestination?.enabled));
    await driver.openPage("offline_packages");
    recordCheck(result, "navigation.offline-packages", Boolean(
      await driver.readElement("page:offline_packages"),
    ));

    adbBestEffort(args.serial, ["reverse", "--remove", `tcp:${args.packageSourceDevicePort}`]);
    adbBestEffort(args.serial, ["shell", "svc", "wifi", "disable"]);
    adbBestEffort(args.serial, ["shell", "svc", "data", "disable"]);
    try {
      await driver.reload();
      await waitForAndroidInteractiveRuntime(
        args.serial,
        E2E_TIMING.startupMs,
        { requirePreservedDisclaimer: true },
      );
      recordCheck(result, "offline.cold-start", true);

      await driver.openPage("map");
      let raster = null;
      await waitFor(async () => {
        const entry = (await driver.readProjection("parity:raster-state:"))[0];
        raster = entry?.id ?? null;
        return raster && /planned:[1-9][0-9]*:loaded:[1-9][0-9]*/.test(raster);
      }, E2E_TIMING.resourceMs, "offline chart raster");
      recordCheck(result, "offline.chart", Boolean(raster), raster);

      await driver.openPage("charts");
      await nativeTransition(result, "open offline plate airport choices", {
        ready: () => driver.readAction("plate-airport-button"),
        act: (readyElement) => driver.openChooser("plate-airport-button", readyElement),
        complete: () => driver.readOption("plate-airport-button", georef.airport_id),
      });
      await nativeTransition(result, "select offline plate airport", {
        ready: () => driver.readOption("plate-airport-button", georef.airport_id),
        act: (readyElement) => driver.selectOption(
          "plate-airport-button",
          georef.airport_id,
          readyElement,
        ),
        complete: async () => {
          const launcher = await driver.readElement("plate-airport-button");
          return launcher?.text?.toUpperCase().includes(georef.airport_id.toUpperCase())
            ? launcher
            : null;
        },
      });
      const label = georef.label_contains.replace(/\s*\(GPS\)\s*/i, " ").replace(/\bRWY\s+/i, " ").replace(/\s+/g, " ").trim();
      const choices = await driver.readProjection("parity:tray-option:");
      if (!choices.length) {
        await nativeTransition(result, "open offline plate choices", {
          ready: () => driver.readElement("plate-chart-button"),
          act: (readyElement) => driver.performAction("plate-chart-button", readyElement),
          complete: async () => (await driver.readProjection("parity:tray-option:")).length > 0,
        });
      }
      const option = (await driver.readProjection("parity:tray-option:"))
        .find((entry) => entry.text.toUpperCase().includes(label.toUpperCase()));
      if (!option) throw new Error(`offline plate ${label} is unavailable`);
      await nativeTransition(result, "select offline plate", {
        ready: () => driver.readElement(option.id),
        act: (readyElement) => driver.performAction(
          `tray-option:${option.id.replace(/^parity:tray-option:/, "")}`,
          readyElement,
        ),
        complete: async () => {
          const launcher = await driver.readElement("plate-chart-button");
          return launcher?.text?.toUpperCase().includes(label.toUpperCase()) ? launcher : null;
        },
      });
      let plate = null;
      await waitFor(async () => {
        plate = (await driver.readProjection("parity:plate-viewport:"))[0];
        return Boolean(plate);
      }, E2E_TIMING.resourceMs, "offline plate image");
      recordCheck(result, "offline.plate", Boolean(plate), plate?.id);
    } finally {
      adbBestEffort(args.serial, ["shell", "svc", "wifi", "enable"]);
      adbBestEffort(args.serial, ["shell", "svc", "data", "enable"]);
      adbBestEffort(args.serial, [
        "reverse",
        `tcp:${args.packageSourceDevicePort}`,
        `tcp:${args.packageSourcePort}`,
      ]);
    }
    result.status = "pass";
    result.finished_at = new Date().toISOString();
    return result;
  }, restoreClock);
}

async function runRawMapInspectorTerrainSmoke(args) {
  const { serial } = args;
  const result = args.result ?? createTestResult("android.raw-map-inspector-terrain-smoke");
  adb(serial, ["logcat", "-c"]);
  await launchFreshAndroidApp(serial, { clearUiPrefs: true, clearCoreSettings: false });
  recordStep(result, "app launched", serial || "default adb device");
  if (await acceptDisclaimerIfPresent(serial)) {
    recordStep(result, "disclaimer accepted");
  }
  await ensureOfflinePackagesReady(serial, result, args);
  await waitForRuntime(serial, result);
  await ensureChartPage(serial, result);
  await inspectAirportFromChartSearch(serial, result, "KPLU");
  await dismissMapSelection(serial, result);
  await inspectRawTerrainSpot(serial, result);
  result.status = "pass";
  result.finished_at = new Date().toISOString();
  return result;
}

const tests = [
  {
    id: "android.flight-plan-route-smoke",
    run: runFlightPlanRouteSmoke,
  },
  {
    id: "android.plate-first-render-smoke",
    run: runPlateFirstRenderSmoke,
  },
  {
    id: "android.raw-map-inspector-terrain-smoke",
    run: runRawMapInspectorTerrainSmoke,
  },
  {
    id: "android.map-follow-ctr-gesture-smoke",
    run: runMapFollowCtrGestureSmoke,
  },
  {
    id: "android.layer-toggle-navdb-regression",
    run: runLayerToggleNavDbRegression,
  },
  {
    id: "android.rotation-session-retention-regression",
    run: runRotationSessionRetentionRegression,
  },
  {
    id: "android.offline-cold-start",
    run: runOfflineColdStart,
  },
  ...RELEASE_JOURNEYS
    .filter((journey) => journey.platforms.includes("android") && releaseJourneyImplementation(journey.id))
    .map((journey) => ({
      id: journey.id,
      run: (args) => runSharedReleaseJourney(args, journey),
    })),
];

async function main() {
  const args = parseArgs(process.argv);
  if (args.help) {
    usage();
    return;
  }
  if (!args.route.trim()) {
    throw new Error("--route must not be empty");
  }
  const selectedTests = args.test
    ? tests.filter((test) => test.id === args.test)
    : tests;
  if (selectedTests.length === 0) {
    throw new Error(`unknown test ${JSON.stringify(args.test)}; available=${tests.map((test) => test.id).join(", ")}`);
  }
  const suite = {
    suite: "android-e2e",
    package: ANDROID_PACKAGE,
    serial: args.serial || null,
    started_at: new Date().toISOString(),
    results: [],
  };
  for (const test of selectedTests) {
    console.log(`# ${test.id}`);
    // The suite owns the native result from the beginning, including failures
    // between transitions (e.g. temporal invariants after a successful drag).
    const result = createTestResult(test.id);
    try {
      suite.results.push(await test.run({ ...args, result }));
    } catch (error) {
      const failed = androidFailureResult(error, result);
      failed.artifacts.push(...captureAndroidFailureDiagnostics(args.serial, E2E_ARTIFACT_DIR, test.id));
      if (error.journeyResult) persistJourneyResult(failed, join(E2E_ARTIFACT_DIR, test.id));
      writeFileSync(join(E2E_ARTIFACT_DIR, "result.json"), `${JSON.stringify(failed, null, 2)}\n`);
      suite.results.push(failed);
      if (args.json) {
        console.log(JSON.stringify(suite, null, 2));
      }
      throw error;
    }
  }
  suite.finished_at = new Date().toISOString();
  suite.status = suite.results.every((entry) => entry.status === "pass") ? "pass" : "fail";
  if (args.json) {
    console.log(JSON.stringify(suite, null, 2));
  } else {
    console.log(`# RESULT ${suite.status}: ${suite.results.length} test(s)`);
  }
}

main().then(
  () => shutdownAndroidSemanticDrivers(),
  (error) => {
    shutdownAndroidSemanticDrivers();
    console.error(`E2E FAILED: ${error.message}`);
    process.exit(1);
  },
);
