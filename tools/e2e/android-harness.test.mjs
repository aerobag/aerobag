// SPDX-FileCopyrightText: 2026 Aerobag contributors
//
// SPDX-License-Identifier: AGPL-3.0-or-later

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import test from "node:test";
import {
  adbArgs,
  assertNoAerobagAnr,
  androidDisplayRotationState,
  androidImeShownFromDumpsys,
  androidImeVisible,
  androidIndexedControlIsActionReady,
  androidInteractiveRuntime,
  androidTag,
  androidOfflinePackagesVisible,
  androidRuntimeReadyForJourney,
  androidRuntimeUiVisible,
  androidStartupProjection,
  androidStartupState,
  androidJourneyEpochMs,
  classifyAndroidRendererFailure,
  classifyAerobagLogcat,
  displayBoundsFromXml,
  destinationCenterEvidence,
  destinationCenterProjectionEvidence,
  findHorizontalScrollSurface,
  findVerticalScrollSurface,
  findNode,
  findAerobagAnrDialog,
  layerToggleNode,
  layerToggleTag,
  renderedFlightPlanSignature,
  restartAndroidAppAcrossSemanticLifecycle,
  verticalScrollTargetIsReachable,
} from "./android-harness.mjs";

test("app layout alone does not prove the OS has finished rotating the display", () => {
  const display = (rotation, layout, animation) => `Display: mDisplayId=0
    mLayoutNeeded=${layout}
    DisplayFrames w=2400 h=1080 r=${rotation}
    ${animation}`;
  assert.deepEqual(androidDisplayRotationState(display(1, false, "no ScreenRotationAnimation")), {
    width: 2400, height: 1080, rotation: 1, layoutPending: false, rotationComplete: true,
  });
  assert.equal(androidDisplayRotationState(display(1, false, "ScreenRotationAnimation: mStarted=true")).rotationComplete, false);
  assert.equal(androidDisplayRotationState(display(0, true, "no ScreenRotationAnimation")).layoutPending, true);
  assert.throws(() => androidDisplayRotationState("transport error"), /Missing WindowManager/);
});

test("Android semantic tags preserve platform-neutral flight-data cell ids", () => {
  assert.equal(
    androidTag({ "resource-id": "flight-data-cell:nexrad_age" }),
    "flight-data-cell:nexrad_age",
  );
});

test("persistent semantic dumps refresh accessibility roots before traversal", () => {
  const source = readFileSync(new URL(
    "../../ui/android-app/app/src/androidTest/java/org/aerobag/app/e2e/SemanticDriverService.java",
    import.meta.url,
  ), "utf8");
  assert.match(source, /AccessibilityNodeInfo root = window\.getRoot\(\);[\s\S]*?root\.refresh\(\);/);
  assert.match(source, /AccessibilityNodeInfo activeRoot = getRootInActiveWindow\(\);[\s\S]*?activeRoot\.refresh\(\);/);
  assert.match(
    source,
    /refreshSubtree \|\| viewId\.startsWith\("parity:"\)[\s\S]*?if \(refreshThisSubtree\) node\.refresh\(\);/,
  );
  assert.match(
    source,
    /appendNode\(\s*output,\s*child,\s*childIndex,\s*semanticPath \+ "\/" \+ childIndex,\s*refreshThisSubtree\s*\)/,
  );
  assert.match(source, /attribute\(output, "state-description", string\(node\.getStateDescription\(\)\)\);/);
});

test(
  "Android restart discards the stopped process's semantic tree before accepting startup",
  async () => {
    const stale = {
      "resource-id": "parity:app-process:old",
      "semantic-path": "0/0/4",
      bounds: "[0,0][100,100]",
    };
    const fresh = {
      "resource-id": "parity:app-process:new",
      "semantic-path": "0/0/1",
      bounds: "[0,0][100,100]",
    };
    const beforeStart = [stale, null, null, null];
    const afterStart = [fresh, fresh];
    const operatingSystemStopped = [false, true, true];
    const events = [];
    let started = false;
    const readProcessNode = async () => (started ? afterStart.shift() : beforeStart.shift());

    const observed = await restartAndroidAppAcrossSemanticLifecycle({
      stopApp: async () => events.push("stop"),
      prepareSemanticDriver: async () => events.push("prepare"),
      startApp: async () => {
        assert.deepEqual(beforeStart, []);
        assert.deepEqual(operatingSystemStopped, []);
        started = true;
        events.push("start");
      },
      readProcessNode,
      readStoppedState: async () =>
        (await readProcessNode()) === null && operatingSystemStopped.shift(),
      timeoutMs: 1_000,
      intervalMs: 0,
    });

    assert.deepEqual(events, ["stop", "prepare", "start"]);
    assert.deepEqual(observed, fresh);
    assert.deepEqual(afterStart, []);
  },
);

test("cloud journeys use host time while deterministic data journeys use fixture time", () => {
  assert.equal(androidJourneyEpochMs("shared.cloud-crossfill", 100, 200), 200);
  assert.equal(androidJourneyEpochMs("shared.replay-track-up", 100, 200), 100);
});

test("recovers only an entirely black screenshot with Android HWUI disabled", () => {
  assert.equal(classifyAndroidRendererFailure({
    drawingEnabled: "0",
    maxChannel: 0,
  }), true);
  assert.equal(classifyAndroidRendererFailure({
    drawingEnabled: "1",
    maxChannel: 0,
  }), false);
  assert.equal(classifyAndroidRendererFailure({
    drawingEnabled: "0",
    maxChannel: 1,
  }), false);
  assert.equal(classifyAndroidRendererFailure({
    drawingEnabled: "0",
    maxChannel: Number.NaN,
  }), false);
});

test("Android renderer recovery is bounded to one retry per journey repetition", () => {
  const source = readFileSync(new URL("release_journey_lab.sh", import.meta.url), "utf8");
  const repetitions = source.slice(
    source.indexOf("run_repetitions()"),
    source.indexOf("android_renderer_recover()"),
  );
  assert.match(repetitions, /renderer_retry=0/);
  assert.match(
    repetitions,
    /\[\[ "\$renderer_retry" == "0" \]\] && android_renderer_recover/,
  );
  assert.match(repetitions, /renderer_retry=1[\s\S]*?continue/);
  assert.match(repetitions, /return "\$status"/);
});

test("Android emulators use direct SwiftShader with real HWUI drawing", () => {
  const launcher = readFileSync(
    new URL("../../ui/android-app/scripts/start_emulator_stack.sh", import.meta.url),
    "utf8",
  );
  assert.deepEqual(
    [...launcher.matchAll(/^\s*-gpu\s+(\S+)/gm)].map((match) => match[1]),
    ["swiftshader"],
    "the emulator's software default can select ANGLE over Vulkan and stall popup rendering",
  );
  assert.match(
    launcher,
    /setprop debug\.hwui\.drawing_enabled 1/,
    "ATD emulators must not qualify an all-black UI through semantics alone",
  );
  assert.match(
    launcher,
    /getprop debug\.hwui\.drawing_enabled[\s\S]*?!= "1"/,
    "emulator readiness must verify that HWUI accepted the setting",
  );
});

function configureEmulatorInput({ serial = "emulator-5564", failure = "", twice = false } = {}) {
  const script = fileURLToPath(new URL("../../ui/android-app/scripts/configure_emulator_input.sh", import.meta.url));
  return spawnSync("bash", ["-c", `
    declare -A scales=([window_animation_scale]=1 [transition_animation_scale]=3 [animator_duration_scale]=0.5)
    adb() {
      printf 'adb %s\n' "$*" >&2
      [[ "$1" == -s && "$2" == emulator-5564 && "$3" == shell && "$4" == settings && "$6" == global ]] || return 90
      if [[ "$5" == put ]]; then
        [[ "$FAILURE" != write ]] || return 23
        [[ "$FAILURE" == ignored ]] || scales[$7]="$8"
      elif [[ "$5" == get ]]; then
        [[ "$FAILURE" != read ]] || return 24
        printf '%s\r\n' "\${scales[$7]}"
      else return 91; fi
    }
    source "$1" "$2" || exit $?
    if [[ "$TWICE" == 1 ]]; then source "$1" "$2" || exit $?; fi
    printf 'scales=%s,%s,%s\n' "\${scales[window_animation_scale]}" "\${scales[transition_animation_scale]}" "\${scales[animator_duration_scale]}"
  `, "test-emulator-input", script, serial], {
    encoding: "utf8", env: { ...process.env, FAILURE: failure, TWICE: twice ? "1" : "0" }, timeout: 5000,
  });
}

test("emulator input disables OS window transforms but preserves application animation", () => {
  const result = configureEmulatorInput({ twice: true });
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /scales=0,0,0.5/);
  assert.doesNotMatch(result.stderr, /animator_duration_scale/);
  const calls = result.stderr.trim().split("\n");
  assert.equal(calls.length, 8, "each idempotent pass sets and reads back both settings");
  assert.equal(calls.filter((line) => line.includes(" get global ")).length, 4);
});

for (const failure of ["write", "read", "ignored"]) {
  test(`emulator input rejects ${failure} settings instead of declaring readiness`, () => {
    const result = configureEmulatorInput({ failure });
    assert.notEqual(result.status, 0);
    assert.doesNotMatch(result.stdout, /scales=/);
    assert.match(result.stderr, failure === "ignored" ? /did not disable/ : /failed/);
  });
}

test("emulator input cannot change a physical tablet's preferences", () => {
  const result = configureEmulatorInput({ serial: "10.65.0.5:46691" });
  assert.notEqual(result.status, 0);
  assert.doesNotMatch(result.stderr, /adb /);
  assert.match(result.stderr, /emulator serial/);
});

test("emulator input is configured before the launcher advertises readiness", () => {
  const launcher = readFileSync(new URL("../../ui/android-app/scripts/start_emulator_stack.sh", import.meta.url), "utf8");
  assert.match(launcher, /configure_emulator_input\.sh" "\$ANDROID_SERIAL"/);
  assert.ok(launcher.indexOf('configure_emulator_input.sh" "$ANDROID_SERIAL"') < launcher.indexOf('echo "Android HWUI drawing enabled"'));
});

test("the adb transport refuses shell gestures even when a helper assembles the command dynamically", () => {
  for (const command of [
    ["shell", "input", "tap", "11", "22"],
    ["shell", "input", "touchscreen", "swipe", "10", "20", "10", "100", "650"],
    ["shell", "cmd input -d 0 motionevent DOWN 1 2"],
    ["shell", "input", "touchscreen", "-d", "0", "draganddrop", "1", "2", "3", "4"],
    ["exec-out", "/system/bin/input", "tap", "11", "22"],
    ["shell", "sh", "-c", "'input touchscreen swipe 1 2 3 4'"],
  ]) {
    assert.throws(() => adbArgs("serial", command), /semantic driver/);
  }
  for (const command of [
    ["shell", "input", "keyevent", "KEYCODE_BACK"],
    ["shell", "input", "text", "tap"],
    ["exec-out", "screencap", "-p"],
    ["shell", "dumpsys", "input_method"],
    ["shell", "settings", "put", "secure", "accessibility_enabled", "1"],
  ]) assert.deepEqual(adbArgs("serial", command), ["-s", "serial", ...command]);
});

test("Android physical taps dispatch once and defer success to semantic completion", () => {
  const harness = readFileSync(new URL("android-harness.mjs", import.meta.url), "utf8");
  const click = harness.slice(
    harness.indexOf("export function clickAndroidSemanticNode"),
    harness.indexOf("function androidPhysicalTapTarget"),
  );
  assert.match(click, /for \(let attempt = 0; attempt < 4; attempt \+= 1\)/);
  assert.match(click, /waitForAndroidSemanticEvent\(serial, 250\)/);
  assert.match(click, /if \(!refreshed\) continue/);
  assert.match(click, /if \(!androidSemanticReadinessStateMatches[\s\S]*continue/);
  assert.doesNotMatch(click, /"shell", "input", "tap"/);
  assert.equal(click.match(/androidPhysicalTapTarget/g)?.length, 1);
  assert.match(click, /return target/);
  assert.doesNotMatch(click, /awaitAndroidPhysicalTouch|physical tap was not received/);

  const activity = readFileSync(new URL(
    "../../ui/android-app/app/src/main/java/org/aerobag/app/MainActivity.kt",
    import.meta.url,
  ), "utf8");
  const dispatch = activity.slice(
    activity.indexOf("override fun dispatchTouchEvent"),
    activity.indexOf("override fun dispatchKeyEvent"),
  );
  assert.match(dispatch, /val handled = super\.dispatchTouchEvent\(event\)/);
  assert.doesNotMatch(dispatch, /publishTouchReceipt/);

  const indexedControl = readFileSync(new URL(
    "../../ui/android-app/app/src/main/java/org/aerobag/app/E2eProjectionView.kt",
    import.meta.url,
  ), "utf8");
  assert.doesNotMatch(indexedControl, /motionEventSpy|publishTouchReceipt/);
  assert.match(indexedControl, /window-focus:\$\{view\.hasWindowFocus\(\)\}/);
  assert.match(indexedControl, /OnWindowFocusChangeListener/);
  assert.match(indexedControl, /e2eIndexedGeometry[\s\S]*\.testTag\(semanticTag\)/);

  const service = readFileSync(new URL(
    "../../ui/android-app/app/src/androidTest/java/org/aerobag/app/e2e/SemanticDriverService.java",
    import.meta.url,
  ), "utf8");
  assert.doesNotMatch(service, /\/await-touch|TouchReceipt/);
  assert.match(service, /respondAction\(socket, tapRenderedNode\(queryOf\(path\)\), "physical tap target rejected\\n"\)/);
  assert.match(service, /return dispatchTimedGesture\(path, 80, "tap"/);
  assert.match(service, /ProviderProjection projection = providerProjection\(tag, true\)/);
  assert.match(service, /fields\.getOrDefault\("window-focus", "false"\)/);
  const providerTapStart = service.indexOf(
    "private Rect renderedTapBounds",
  );
  const providerTap = service.slice(
    providerTapStart,
    service.indexOf("private boolean currentProviderTargetMatches", providerTapStart),
  );
  const indexedProviderTap = providerTap.slice(0, providerTap.indexOf("AccessibilityNodeInfo node"));
  assert.match(indexedProviderTap, /currentProviderTargetMatches\(/);
  assert.match(indexedProviderTap, /return new Rect\(expectedBounds\)/);
  assert.doesNotMatch(indexedProviderTap, /resolveRenderedNode/);
  assert.doesNotMatch(indexedProviderTap, /getRootInActiveWindow\(\)/);

  const mapExplorer = readFileSync(new URL(
    "../../ui/android-app/app/src/main/java/org/aerobag/app/MapExplorerPage.kt",
    import.meta.url,
  ), "utf8");
  const airportInfoFact = mapExplorer.slice(
    mapExplorer.indexOf("internal fun AirportInfoFact("),
    mapExplorer.indexOf("private fun AirportRunwayDiagram("),
  );
  const mapSelectionItemButton = mapExplorer.slice(
    mapExplorer.indexOf("internal fun MapSelectionItemButton("),
    mapExplorer.indexOf("internal fun MapSelectionItemIcon("),
  );
  assert.match(mapExplorer, /semanticTag = fact\.actionId\?\.let[\s\S]*airport-info-time-toggle/);
  assert.match(airportInfoFact, /e2eIndexedControl/);
  assert.doesNotMatch(airportInfoFact, /testTag\(semanticTag\)/);
  assert.match(mapSelectionItemButton, /e2eIndexedControl\([\s\S]*semanticTag = testTag/);
  assert.match(mapSelectionItemButton, /e2eIndexedControl\([\s\S]*clickable/);
  assert.doesNotMatch(mapSelectionItemButton, /testTag\(testTag\)/);
});

test("Android semantic actions wait for their rendered surface to reach the screen", () => {
  const button = {
    enabled: "true",
    bounds: "[10,20][30,40]",
    "semantic-path": "projection-provider:12",
    visible: "true",
    "center-reachable": "false",
  };
  assert.equal(androidIndexedControlIsActionReady(button), false);
  assert.equal(androidIndexedControlIsActionReady({
    ...button,
    "center-reachable": "true",
  }), true);
});

test("Android runtime startup rejects a semantic tree whose surface is not reachable", () => {
  const state = { ready: "true", disclaimer_required: "false", page: "Map" };
  const home = {
    enabled: "true",
    visible: "true",
    bounds: "[10,20][30,40]",
    "semantic-path": "projection-provider:12",
    "center-reachable": "false",
  };
  assert.equal(androidIndexedControlIsActionReady(home), false);
  assert.equal(androidInteractiveRuntime(state, home), null);
  const readyHome = {
    ...home,
    "center-reachable": "true",
  };
  assert.equal(androidIndexedControlIsActionReady(readyHome), true);
  assert.equal(androidIndexedControlIsActionReady({
    ...readyHome,
    "semantic-path": "1/0/4",
  }), false);
  assert.deepEqual(androidInteractiveRuntime(state, readyHome), {
    state,
    home: readyHome,
  });
  const retainedPackages = { ...state, page: "OfflinePackages" };
  assert.deepEqual(androidInteractiveRuntime(retainedPackages, readyHome), {
    state: retainedPackages,
    home: readyHome,
  });
  assert.equal(androidInteractiveRuntime({ ...retainedPackages, ready: "false" }, readyHome), null);
});

test("detects only a rendered Android input-method window", () => {
  assert.equal(androidImeVisible(
    '<hierarchy><node package="com.android.inputmethod.latin" class="android.inputmethodservice.KeyboardView" /></hierarchy>',
  ), true);
  assert.equal(androidImeVisible(
    '<hierarchy><node package="org.aerobag.app" class="android.widget.EditText" /></hierarchy>',
  ), false);
});

test("reads Android's explicit input-method visibility state", () => {
  assert.equal(androidImeShownFromDumpsys("Input method client state:\n  mInputShown=true\n"), true);
  assert.equal(androidImeShownFromDumpsys("Input method client state:\n  mInputShown=false\n"), false);
});

function anrDialogXml(title, { waitEnabled = true } = {}) {
  return `<hierarchy>
    <node text="${title}" resource-id="android:id/alertTitle" package="android" />
    <node text="Close app" resource-id="android:id/aerr_close" package="android" enabled="true" />
    <node text="Wait" resource-id="android:id/aerr_wait" package="android" enabled="${waitEnabled}" bounds="[70,1300][1010,1426]" />
  </hierarchy>`;
}

test("parses UIAutomator single-quoted attributes containing JSON", () => {
  const tag = 'parity:tray-option:{"procedure_id":"I32R","enroute_transition":"OVR"}';
  const xml = `<hierarchy><node resource-id='${tag}' class="android.view.View" /></hierarchy>`;
  assert.equal(findNode(xml, (node) => node["resource-id"] === tag)?.class, "android.view.View");
});

test("distinguishes the offline package bootstrap from its navigable runtime page", () => {
  const packagePanel = '<node resource-id="parity:offline-packages-panel" />';
  assert.equal(androidRuntimeUiVisible(`<hierarchy>${packagePanel}</hierarchy>`), false);
  const runtimeBehindPackageGate =
    `<hierarchy>${packagePanel}<node resource-id="parity:primary-navigation" /></hierarchy>`;
  assert.equal(androidRuntimeUiVisible(runtimeBehindPackageGate), true);
  assert.equal(androidOfflinePackagesVisible(runtimeBehindPackageGate), true);
  assert.equal(androidRuntimeReadyForJourney(runtimeBehindPackageGate), false);
  assert.equal(androidRuntimeReadyForJourney(
    '<hierarchy><node resource-id="parity:primary-navigation" /></hierarchy>',
  ), true);
});

test("parses explicit Android startup acknowledgements", () => {
  const xml = `<hierarchy><node resource-id="parity:startup-state:ready:true:disclaimer_required:false:persisted_page:Settings" /></hierarchy>`;
  assert.deepEqual(androidStartupState(xml), {
    ready: "true",
    disclaimer_required: "false",
    persisted_page: "Settings",
  });
});

test("disclaimer completion can observe core state before full startup readiness", () => {
  const xml = `<hierarchy><node resource-id="parity:startup-state:ready:false:disclaimer_required:false:persisted_page:Map" /></hierarchy>`;
  assert.deepEqual(androidStartupProjection(xml), {
    ready: "false",
    disclaimer_required: "false",
    persisted_page: "Map",
  });
  assert.equal(androidStartupState(xml), null);
});

test("vertical scrolling skips flight-plan horizontal scrollers", () => {
  const xml = `<hierarchy>
    <node class="android.widget.HorizontalScrollView" package="org.aerobag.app" scrollable="true" bounds="[388,143][1065,243]" />
    <node resource-id="parity:plan-list" class="android.view.View" package="org.aerobag.app" scrollable="true" bounds="[89,248][1065,2014]" />
  </hierarchy>`;
  assert.equal(findVerticalScrollSurface(xml)?.["resource-id"], "parity:plan-list");
});

test("horizontal scrolling recognizes an untagged Altitude Planner control strip", () => {
  const xml = `<hierarchy>
    <node class="android.widget.HorizontalScrollView" package="org.aerobag.app" scrollable="true" bounds="[15,208][1065,355]" />
    <node resource-id="parity:altitude-comparison-panel" class="android.view.View" package="org.aerobag.app" scrollable="true" bounds="[15,620][1065,1650]" />
  </hierarchy>`;
  assert.equal(findHorizontalScrollSurface(xml)?.class, "android.widget.HorizontalScrollView");
});

test("vertical scrolling rejects controls clipped beyond the list viewport", () => {
  const xml = `<hierarchy>
    <node class="android.view.View" package="org.aerobag.app" scrollable="true" bounds="[59,274][1021,2117]" />
    <node resource-id="parity:settings-toggle:debug_tile_labels" package="org.aerobag.app" bounds="[59,2058][1021,2164]" />
    <node resource-id="parity:settings-toggle:debug_nexrad_tile_labels" package="org.aerobag.app" bounds="[59,2164][1021,2180]" />
  </hierarchy>`;
  assert.equal(
    verticalScrollTargetIsReachable(xml, "parity:settings-toggle:debug_tile_labels"),
    true,
  );
  assert.equal(
    verticalScrollTargetIsReachable(xml, "parity:settings-toggle:debug_nexrad_tile_labels"),
    false,
  );
});

test("recognizes an Aerobag ANR without dismissing it", () => {
  assert.equal(
    findAerobagAnrDialog(anrDialogXml("Aerobag isn't responding"))?.text,
    "Aerobag isn't responding",
  );
  assert.equal(findAerobagAnrDialog(anrDialogXml("Another app isn't responding")), null);
});

test("fails a journey when Aerobag has an ANR dialog even if its UI remains visible", () => {
  const xml = `${anrDialogXml("Aerobag isn't responding")}<node package="org.aerobag.app" />`;
  assert.throws(() => assertNoAerobagAnr(xml), /Aerobag ANR detected/);
});

test("classifies only Aerobag fatal, ANR, death, and consumed projection evidence", () => {
  assert.deepEqual(classifyAerobagLogcat(`
08-03 AndroidRuntime E FATAL EXCEPTION: main
08-03 AndroidRuntime E Process: com.android.systemui, PID: 50
08-03 ActivityManager E ANR in com.android.systemui
`), []);
  const evidence = classifyAerobagLogcat(`
08-03 AndroidRuntime E FATAL EXCEPTION: main
08-03 AndroidRuntime E Process: org.aerobag.app, PID: 123
08-03 ActivityManager E ANR in org.aerobag.app (org.aerobag.app/.MainActivity)
08-03 ActivityTaskManager W Force finishing activity org.aerobag.app/.MainActivity
08-03 AndroidLiveFeeds E prepared notams/v1 projection is unavailable
`);
  assert.equal(evidence.length, 4);
  assert.match(evidence.join("\n"), /FATAL EXCEPTION/);
  assert.match(evidence.join("\n"), /ANR in org\.aerobag\.app/);
  assert.match(evidence.join("\n"), /Force finishing/);
  assert.match(evidence.join("\n"), /projection is unavailable/);
});

test("extracts real bounds and an ordered rendered plan signature", () => {
  const xml = `<hierarchy>
    <node package="org.aerobag.app" bounds="[0,24][1920,1080]" content-desc="parity:plan-state:rows:3:active:row-b:from:row-a:to:row-b" />
    <node package="org.aerobag.app" bounds="[20,100][400,180]" content-desc="parity:plan-row:row-a" />
    <node package="org.aerobag.app" bounds="[30,110][200,160]" text="KRNT" />
    <node package="org.aerobag.app" bounds="[20,200][400,280]" content-desc="parity:plan-row:row-b" />
    <node package="org.aerobag.app" bounds="[30,210][200,260]" text="KPWT" />
  </hierarchy>`;
  assert.deepEqual(displayBoundsFromXml(xml), {
    left: 0, top: 24, right: 1920, bottom: 1080, width: 1920, height: 1056,
  });
  assert.deepEqual(renderedFlightPlanSignature([
    { "resource-id": "parity:plan-state:rows:3:active:row-b:from:row-a:to:row-b" },
    { "resource-id": "parity:plan-row:row-b", bounds: "[20,200][400,280]", text: "KPWT" },
    { "resource-id": "parity:plan-row:row-a", bounds: "[20,100][400,180]", text: "KRNT" },
  ]), {
    rowCount: 3,
    stateTag: "parity:plan-state:rows:3:active:row-b:from:row-a:to:row-b",
    rows: [
      { tag: "parity:plan-row:row-a", label: "KRNT" },
      { tag: "parity:plan-row:row-b", label: "KPWT" },
    ],
  });
});

test("destination centering rejects stale trays and geographically displaced results", () => {
  const selectionXml = (airport, selected, offsetPx) => `<hierarchy>
    <node content-desc="parity:map-selection-tray" />
    <node content-desc="parity:map-selection-item:airport-${airport}" />
    <node content-desc="parity:map-selection-selected:${selected}" />
    <node content-desc="parity:map-selection-center:${selected}:offset-px:${offsetPx}" />
  </hierarchy>`;

  assert.equal(destinationCenterEvidence(selectionXml("KUKI", "KUKI", 0), "KPLU").matched, false);
  assert.equal(destinationCenterEvidence(selectionXml("KPLU", "KPLU", 120), "KPLU").matched, false);
  assert.deepEqual(destinationCenterEvidence(selectionXml("KPLU", "KPLU", 3), "KPLU"), {
    matched: true,
    airportItemTag: "parity:map-selection-item:airport-KPLU",
    selectedTag: "parity:map-selection-selected:KPLU",
    probeTag: "parity:map-selection-center:KPLU:offset-px:3",
    offsetPx: 3,
  });

  const projection = (state) => [{ state }];
  assert.equal(destinationCenterProjectionEvidence(
    projection("selected:KUKI:category:airport:text:KUKI:centered:KUKI:offset-px:0"),
    "KPLU",
  ).matched, false);
  assert.equal(destinationCenterProjectionEvidence(
    projection("selected:KPLU:category:navaid:text:KPLU:centered:KPLU:offset-px:0"),
    "KPLU",
  ).matched, false);
  assert.equal(destinationCenterProjectionEvidence(
    projection("selected:KPLU:category:airport:text:KPLU:centered:KPLU:offset-px:120"),
    "KPLU",
  ).matched, false);
  assert.deepEqual(destinationCenterProjectionEvidence(
    projection("selected:KPLU:category:airport:text:KPLU:centered:KPLU:offset-px:3:detail:none"),
    "KPLU",
  ), {
    matched: true,
    selected: "KPLU",
    category: "airport",
    centered: "KPLU",
    probeTag: "parity:map-selection-center:KPLU:offset-px:3",
    offsetPx: 3,
  });
  assert.equal(destinationCenterProjectionEvidence(
    projection("selected:KPLU:category:airport:text:KPLU:centered:KPLU:offset-px:3:detail:none:future:value"),
    "KPLU",
  ).matched, true);
  assert.equal(destinationCenterProjectionEvidence(
    projection("selected:KPLU:category:airport:text:KPLU:centered:KPLU:offset-px::detail:none"),
    "KPLU",
  ).matched, false);
});

test("maps core layer IDs to Android's exported parity tags", () => {
  const xml = `<hierarchy>
    <node resource-id="parity:tray-option:TerrainWarning" checked="true" />
    <node resource-id="parity:tray-option:Nexrad" checked="false" />
  </hierarchy>`;

  assert.equal(layerToggleTag("terrain_warning"), "parity:tray-option:TerrainWarning");
  assert.equal(layerToggleTag("nexrad"), "parity:tray-option:Nexrad");
  assert.equal(layerToggleNode(xml, "terrain_warning")?.checked, "true");
  assert.equal(layerToggleNode(xml, "nexrad")?.checked, "false");
  assert.throws(() => layerToggleTag("unknown"), /unsupported E2E map layer/);
});
