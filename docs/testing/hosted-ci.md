# Hosted CI Invariants

Read this before changing or diagnosing GitHub Actions. Aerobag's hosted tests
must prove the same contracts as local tests without inheriting local machine
state. A green run is meaningful only when its inputs, selected tests, and
readiness conditions are explicit.

## Test Topology

| Workflow | Scope | When it runs |
| --- | --- | --- |
| `.github/workflows/ci.yml` | Fixture-free Rust, web, Android JVM/static, formatting, and workflow checks | Every push and pull request |
| `.github/workflows/fixture-ci.yml` | Compact tests against the pinned `aerobag/test-artifacts` repository | Every push and pull request |
| `.github/workflows/heavy-fixture-ci.yml` | Full NMS NOTAM and NEXRAD fixture replays | Relevant pushes and pull requests; weekly schedule; manual dispatch |
| `.github/workflows/e2e-ci.yml` | Native Android, Chrome-on-Android, and headless web journeys | Every push and pull request |
| `.github/workflows/reuse.yml` | REUSE licensing compliance | Every push and pull request |

Keep independently actionable tests in independently named jobs or report their
JUnit cases through `tools/ci/junit_summary.py`. Do not collapse unrelated
failures into one suite-wide boolean.

Android failure collection attempts bounded native/managed thread stacks on
emulators before slower hierarchy/screenshot diagnostics. This identifies a
blocked command owner while the stall still exists. It does not restart adbd
or attempt privilege elevation on physical tablets; unsupported or timed-out
dumps are recorded in diagnostic errors while the other captures continue.

The green `CI` workflow is not the status of `E2E main`. Android shared journeys
already run all priorities on ordinary main/PR E2E runs; web runs p0 there and
adds p1/p2 for release tags, schedules, and explicit candidate runs. Inspect
existing E2E failures before staging, including still-relevant ancestor failures
when a newer push canceled its predecessor. Do not call a repeated application
timeout an infrastructure flake without examining its retained action/rendering
evidence. This does not add a second full qualification wait before staging.

## Android timing advisory

Open [End-to-end CI](https://github.com/aerobag/aerobag/actions/workflows/e2e-ci.yml)
and select a first-attempt **E2E main** run. Its summary under **E2E aggregate**
shows the next forecast, the score so far, and links from past warnings to the
jobs that tested them. The advisory runs after the required verdict, including
on red runs. It has no vote in qualification.

**What gets predicted?** Will a control in a particular Android release-journey
shard hit its action or completion deadline on the very next main push or
scheduled run? The [reporter](../../tools/ci/android_timing.py) groups
`diagnostics.user_transitions` by shard and `ready_state.test_id`. Each
successful shard supplies one median of `response_ms - response_target_ms`
per control. This excludes setup, skipped actions and controls without an ID.
Three consecutive positive medians trigger a warning. Six taps in one run
still supply one observation. During warmup the summary shows measured times.

**How to read the score.** Each saved prediction is tested once. A failure
requires a failed action or completion whose measured response reached its
`response_budget_ms`. A slow pass is still a pass. Compare the deadline rate
among warned controls with the rate among controls that had enough history
and received no warning. The summary also reports how many forecastable
failures were caught. Check the counts before trusting a percentage.
Repeated forecasts for a control can share observations.

An exploratory replay of runs #371–391 includes the failures that led to
this rule. It would have
warned before the [December 12](https://github.com/aerobag/aerobag/actions/runs/48920002240/job/150461002797)
and [December 20](https://github.com/aerobag/aerobag/actions/runs/50642739642/job/156270269834)
Layers timeouts and missed the [December 16 airport panel](https://github.com/aerobag/aerobag/actions/runs/49885059096/job/153740340319).
Three warnings would have been false alarms and one could not be scored.
All six came before the graphics change in run #389. Live scoring starts
with an empty history so the replay cannot inflate the measured results.

If a shard stops early, its recorded deadline failure still counts. Other
predictions in that shard are unscored, as are missing controls and missing
reports. Gaps break the three-run streak. The summary counts deadline failures
without a forecast separately. Reruns, PRs, tags and manual runs cannot add
votes or erase a first-attempt failure. A warning identifies a symptom.
Use the linked evidence to diagnose its cause.

The `android-timing-v1` artifact contains `summary.md` and `report.json`.
Download it from the summary or use `gh run download RUN_ID -n android-timing-v1`.
`score` holds counts and recent events. `runs` retains up to 90 outcomes plus
the preceding forecast. Each shard records the job, emulator, reported graphics
adapter, and control medians for action, completion and overall response.
`warning` is true, false or null (insufficient evidence). The next run reads
this compact history before the original diagnostics expire. If history is
unavailable, the score starts fresh. Change the artifact name and schema when
changing the rule so different experiments stay separate.

## Service notices and transient warnings (December 20)

In [run #393](https://github.com/aerobag/aerobag/actions/runs/50691741072/job/156424778568)
the Android status panel opened after the last notice was read. Scanning
the rows took 115 ms. The completion check then spent 6,040 ms looking for
the panel, and the failure screenshot showed neither panel nor launcher.
When the last warning clears, the app removes both. The trace cannot tell
which warning cleared. In [run #391](https://github.com/aerobag/aerobag/actions/runs/50686539197/job/156409231326)
and a local run of the same check, the launcher was already gone and the
test skipped the scan. The preceding 19 measured medians for that panel
were all below the 3,000 ms target. A timing warning would not have
anticipated this failure.

`shared.service-notifications` now uses the existing `mixed` feed profile.
Its stale TFR warning must remain after the user reads the notices. Both
platforms must reopen the panel, scan all rows, find that warning, verify
the unread aggregate is absent and dismiss the panel. Both real journeys
passed. The model tests use the production transition runner and reject a
lost launcher, a different warning, an offscreen aggregate, an empty scan
and a panel that vanishes during the scan.

## Android gesture delivery (December 20)

The [December 16 airport scroll](#airport-info-drag-delivery-december-16)
investigation exposed a second user of shell swipes in the native map-follow
journey. A controlled API 34 experiment held the map's initial DOWN handler
for 665 or 900 ms during a 650 ms drag. Both shell trials produced zero MOVE
samples and zero map offset. Sending the full stroke through Android's
`dispatchGesture` preserved 41 samples in both delayed trials. Count the
historical samples as well as the event itself, since Android can batch an
entire path into one MOVE. In one 900 ms trial Android reported delivery
276 ms before the app finished handling UP. The journey still checks that
CTR stays engaged, that the offset reaches 80 px and that it survives zoom.

[Driver protocol 35](../e2e-tests.md#android-physical-gestures) also covers
the map inspection point and the second tap on the retained replay control.
The qualification audit checks helpers for new shell gestures and the ADB
transport rejects them at runtime. The controlled failure was in drag
delivery. Neither tap was implicated in a hosted failure.

## Android ownship selection (December 20)

The [map-follow](https://github.com/aerobag/aerobag/actions/runs/50686539197/job/156407869893)
and [layer-toggle](https://github.com/aerobag/aerobag/actions/runs/50686539197/job/156407869860)
tests stopped **before** tapping Bad AP. GPS was selected and already supplied
a position, which made the map-follow probe available. Keep the guard against
an already satisfied transition. Require the active ownship source to be
`__bad_autopilot__` with a position, then check the map probe. A position
from another source cannot establish that the selection worked.

## Android popup rendering (December 20)

[Run 50642739642](https://github.com/aerobag/aerobag/actions/runs/50642739642/job/156270269834)
tested client and server `bd1808b7`. Android `shared.receiver-replay` timed
out opening Layers to restore traffic. The app handled DOWN and UP. All 21
observations missed the actionable option within the six-second budget. The
first dump in `failure.png.threads.txt` caught the UI thread waiting in
`syncAndDrawFrame` and RenderThread waiting in `eglMakeCurrent` on the
emulator pipe. The popup missed Android's surface synchronization deadline
and appeared in the later screenshot. The [December 12 failure](https://github.com/aerobag/aerobag/actions/runs/48920002240/job/150461002797)
was the same menu while hiding traffic.

Both runners used emulator 37.3.10 (16970787). Its `-gpu software` selected
ANGLE over Vulkan SwiftShader. The shared launcher now requests direct GLES
with `-gpu swiftshader`. Check the `Graphics Adapter` line in `emulator.log`
when updating runtimes. Both paths mention SwiftShader, but only the former
includes ANGLE.

Five paired local runs used the archived APK, driver, baseline and fixture,
API 34 AOSP ATD, two guest CPUs and the original 1080×2400 display. From the
rewind to 2 seconds through reopening Layers, the emulator process had 22 ms
of CPU time per 20 ms period across four host cores. The pairs alternated
host CPU sets. All five original runs timed out with handled taps and
RenderThread blocked on the emulator pipe. All five direct runs passed in
3,258–4,496 ms for that interaction (median 3,937 ms). Applying the limit
earlier when hiding traffic reproduced the December 12 timeout in two more
pairs. Direct GLES passed both. A fresh launch through the changed script
took 1,611 ms normally and 3,256 ms under the rewind limit. The three-second
target was still missed under stress. The runner's exact CPU contention
remains unknown. Full HWUI drawing, input, assertions and deadlines are
unchanged. Google ATD's plate screenshot check and the Google APIs Chrome
offline recovery test also passed with direct GLES. Local evidence is
under `/tmp/aerobag-ci-50642739642`.

## Airport-Info Drag Delivery (December 16)

Run [49885059096](https://github.com/aerobag/aerobag/actions/runs/49885059096)
failed Android shard `s2` in `shared.airport-info`: one shell swipe returned
after 756 ms, but the scroll position never changed within the existing
five-second completion budget. Both archived client and server were
`9e446b975b895c66a10913ec963b20e67ee89e86`. Later runs of that same revision
passed without a code fix. The first failure's thread dump shows the app main
thread waiting for RenderThread, which was waiting for an emulator graphics
response during buffer creation. It establishes the blocker at capture time,
not when the initial touch was delivered.

Android 14's [shell swipe implementation](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-14.0.0_r1/services/core/java/com/android/server/input/InputShellCommand.java)
starts its duration before synchronously delivering DOWN. If that delivery
consumes the duration, it skips every MOVE and sends only DOWN/UP. The shared
Android drag now uses the test driver's `dispatchGesture`, as physical taps
and scrolling already do: submit the complete path, then await its delivery
callback. It revalidates the rendered target's identity, geometry and input
readiness before dispatch. The gesture remains 650 ms, semantic completion
remains a separate check, and rejected/canceled gestures fail without retry.
Driver protocol 34 is required. Airport-info completion now retains its raw
scroll projection on failure instead of replacing unchanged positions with null.

The controlled JavaScript regression models a 900 ms DOWN-delivery stall and
fails with the old driver. Native tests exercise complete path submission,
delayed completion, cancellation/rejection, stale/unmounted targets and invalid
coordinates. This repairs a concrete lost-input mechanism consistent with the
failure; it does not establish that the emulator graphics stall itself is fixed.
Focused real runs pass airport-info on Android and desktop Chrome, plus Android
chart panning and plate operation. These use the failed run's application and
fixture with the rebuilt driver; the APK was locally re-signed to share the
driver's test identity, with every application payload verified unchanged.
Original artifacts and local evidence are under `/tmp/aerobag-ci-49885059096`.

## Robolectric SDK Downloads (December 12)

Follow-up [CI run 48936962404](https://github.com/aerobag/aerobag/actions/runs/48936962404)
on `dbfe7b10` failed 32 Android JVM test classes while fetching
`android-all-instrumented:14-robolectric-10818077-i7`: Maven Central returned
HTTP 429. Robolectric's runtime downloader bypassed Gradle's repository cache,
so the successful local preflight's Maven cache did not reproduce the hosted
environment.

`prepareRobolectricSdks` now resolves the instrumented SDK jars for API 28 and
34 as ordinary Gradle dependencies and copies them into the build directory.
Every unit-test task depends on that preparation and sets
`robolectric.dependency.dir`, so a missing jar fails locally instead of falling
back to a network fetch. This follows [Robolectric's local SDK loading guidance](https://robolectric.org/blog/2023/11/11/improving-android-all-downloading/).
The existing Gradle-download cache includes these artifacts. Keep the pinned
instrumented versions aligned with Robolectric and the SDKs selected by tests;
each SDK has a separate configuration to prevent Gradle's version-conflict
resolution from discarding an older SDK. Cold dependency preparation still
requires Maven access, like the rest of the Gradle build.

A controlled empty Maven cache and a local repository that always returned 429
made the old API 28/34 tests fail. After Gradle preparation, all 405 JVM tests
passed with Gradle offline and the same rejecting repository, without another
runtime repository request.

## Chrome startup and unopened pages (December 20)

The [first attempt on 39330c1c](https://github.com/aerobag/aerobag/actions/runs/50691741072/job/156423486042)
timed out evaluating initial METAR readiness. Two consecutive renderer tasks
took 854 and 2,330 ms against a 3,000 ms CDP deadline. In the second task,
the unopened flight-plan page's `measureGroupBoxes` callback forced style
calculation and layout of 1,147 objects. Layout alone took 1,567 ms of wall
time and 47 ms of thread CPU. The [December 12 change](#startup-layout-and-native-rendering-stalls-december-12)
had removed a different measurement during mount.

On a four-core API 34 emulator the original hosted bundle showed the same
callback but completed in time. A local build of the old page code reproduced
the timeout with the trace ending inside that same 1,147-object layout.
The comparison build used identical WebAssembly and build metadata.
`PageLayer` now mounts a page on first visit and retains it on subsequent
switches. The initial map no longer runs the flight-plan callback. The
component test checks the first layout and retention of a draft across
switches. All 34 web journeys and the Chrome-on-Android recovery journey
passed locally with the original deadlines. Scheduling delays can still
affect the remaining startup work.

## Startup Layout and Native Rendering Stalls (December 12)

Scheduled run [48920002240](https://github.com/aerobag/aerobag/actions/runs/48920002240)
on server `901feef4` qualified retained client `f3d9d8a6`. Chrome-on-Android
timed out evaluating initial METAR readiness, and Android shard `s2` timed out
opening the traffic-layer chooser in `shared.receiver-replay`. The preceding
scheduled runs of the same revision passed; that does not establish reliability.

Chrome's startup trace retained a 3,045 ms renderer task with only 158 ms of
thread CPU. Its initial React commit included a full-page layout of 1,149 dirty
objects, taking 1,730 ms wall time and 45 ms CPU. The hidden flight-plan workspace
measured geometry synchronously in `componentDidMount`, forcing that layout
inside the commit. Its existing ResizeObserver now supplies the initial
measurement after browser layout, before paint, as it already does on resize.
This removes this workspace's forced layout from the initial React commit;
other components still measure geometry, and emulator scheduling and graphics
delays remain possible. The component regression fails on the old mount
and covers initial measurement, resize, clipping to half the available height,
unmount and remount. Slot-transition tests remain intact.

Focused verification passed all six workspace component tests, all six real
web workspace assertions, and the real Chrome-on-Android live-feed journey
(v1, SSE v2, offline/backoff interruption, recovered v3, no current-manifest
requests). With emulator 37.3.10 and four host CPUs, the initial React function
took 255 ms before the change and 55 ms after it. This is a local trace
comparison, not a hosted latency guarantee or a reproduction of the full stall.

The native tap was delivered, but the chooser was not actionable within its
six-second response budget. Android recorded multi-second frames and popup
SurfaceSyncGroup timeouts. The later screenshot shows the open chooser; the
later thread dump finds the main and render threads idle. These captures do
not identify the exact blocker during the missed deadline. The original APK
and fixture passed locally with emulator 37.3.10, API 34 AOSP ATD and four host
CPUs allocated to the emulator. Direct SwiftShader and a bounded shader-worker
pool were also investigated under constrained CPU allocation, without a causal
reproduction establishing a native fix. Do not report this native failure as
fixed merely because a subsequent run passes. No backend, deadline, assertion,
or retry policy was changed at that point. See the [December 20 comparison](#android-popup-rendering-december-20)
for the subsequent reproduction and renderer change.

Investigation also found that the shared runtime's `failure.png` capture ran
before the suite's thread-first diagnostic collector. A screenshot can wait
for the renderer and let a transient stall clear before the dump. Android
failure-frame capture now saves bounded thread evidence to
`failure.png.threads.txt` before requesting any image; the later `threads.txt`
cannot overwrite it. Ordinary screenshots do not collect stacks. Controlled
tests run the real shared failure path with a screenshot that releases the
modeled stall, and cover dump failure without suppressing the screenshot.
This repairs diagnostic ordering, not the native rendering stall itself.

Original artifacts, verified application/fixture archives and local comparisons
are under `/tmp/aerobag-ci-48920002240`. The archived qualification manifest is
authoritative for the client revision; the run's server SHA alone does not
identify the APK or browser application being tested.

## TAC Reference Menu Readiness (November 29)

Scheduled run [46292451067](https://github.com/aerobag/aerobag/actions/runs/46292451067/attempts/1)
on `c69859e7` failed Android shard `s2` in
`shared.plate-advisories-and-references`. Opening the TAC family menu completed
after 912 ms with a visible legend accessory reporting `window-focus:false`.
The next action exhausted its 3000 ms readiness budget without sending input;
the failure diagnostic then found the same control with `window-focus:true`.
ADB, screenshots, logcat and native thread capture remained responsive. The
main thread was waiting for RenderThread, which was waiting for an emulator
graphics response during texture creation. That identifies where rendering was
blocked at capture time, not the underlying cause of the delay.

The journey now completes menu opening only when `readAction` reports the
accessory ready for input, matching the interactive-content contract of
`openOption`. Visibility alone does not finish this transition. The existing
6000 ms opening-response and 3000 ms next-action-readiness budgets are unchanged,
and each action still sends input once. A controlled regression using the real
transition runner holds focus for 3500 ms after publishing the visible menu.
The old code fails with the same reference-document readiness timeout; the fix
waits in menu opening and succeeds. Both platform boundaries also reject absent,
disabled, permanently unfocused or too-late controls, lost clicks and wrong-page
completion without retrying input.

All five assertions in the affected journey pass on real Android and desktop
Chrome with the failed run's verified applications and fixture. The original
journey also passed locally, including with the emulator and harness restricted
to four host CPUs, so those runs do not reproduce or explain the hosted graphics
delay. This fixes premature menu completion; it does not establish a repair for
emulator rendering stalls or the separate November 24 device/ADB stall.

## Flight-Plan Navigation Readiness (November 25)

Scheduled run [45684776998](https://github.com/aerobag/aerobag/actions/runs/45684776998/attempts/1)
on `a0018582` failed Android shard `s2` in
`shared.flight-plan-edit-and-navigate`. ADB, thread capture, screenshots and
logcat remained available. The previous `activate_leg KPAE` action completed
when its menu disappeared, with observed session revision still `241`. NEXT's
pre-action check then saw revision `245` and guidance `KRNT -> KPAE`, the
requested earlier leg. No NEXT input was sent. The journey accepted any changed
plan-state string as NEXT completion, even though `KPAE -> S88` had not been
activated. The earlier comparison string was not retained, so the precise
field that changed in that interval is unknown.

Row activation now requires both menu closure and rendered guidance targeting
the selected row UID. NEXT requires the exact expected from/to row UIDs instead
of accepting any changed plan-state string. Failed observations retain the
actual menu/guidance state. The controlled regression runs the real transition
runner, closes the menu before publishing guidance, and reproduces the hosted
precondition error with the old implementation. It also checks reversed update
ordering, already-selected legs, unrelated highlight changes, wrong/missing
guidance and lost clicks on both platform driver boundaries. The complete
17-assertion journey also passes on real Android and desktop Chrome using the
failed run's verified applications and fixture. Deadlines and single-action
delivery are unchanged.

## Android Device Stall and Cleanup Errors (November 24)

Scheduled run [45478449344](https://github.com/aerobag/aerobag/actions/runs/45478449344/attempts/1)
on `8f13d490` failed only Android shard `s2` and its aggregate. Eleven journeys
passed before `shared.nexrad-frames` failed during `app.reset`, before its
NEXRAD actions. One observation confirmed the old app was removed; the next
`adb shell dumpsys activity activities` timed out. Subsequent PID, logcat,
screenshot, activity and window captures also timed out. The retained evidence
establishes device/ADB unresponsiveness, but not its underlying cause.

The runner still had about 93 GB free. The previous passing scheduled run
`45270406779` used the same emulator version (`37.3.10.0`, build `16970787`) and
had the same graphics warnings. Neither disk exhaustion nor those warnings
explain this incident; a passing fresh-runner rerun cannot establish a fix.

Clock/network restoration then failed with another ADB timeout and replaced
the initiating error in the suite's headline result. Cleanup now retains the
original error, journey result, observation evidence and artifacts, adding
restoration errors separately. Cleanup failure after successful work still
fails the test. Shared journey results are persisted again after cleanup so
both the per-journey and suite artifacts retain that evidence. Controlled
regressions exercise the real journey runner and result persistence, including
nested restoration failures. This repairs error reporting; it does not change
application behavior, deadlines, retries, or claim to repair the device stall.
The focused NEXRAD and offline-cold-start Android journeys pass with the patched
harness and the original run's verified APK, fixture and app-data baseline.

## Dependency Cache Boundaries

The November 18 run `44403792714` on `411a0cf3` failed during Gradle
configuration: dozens of established Maven dependencies appeared missing. The
same commit passed on a second cold-cache runner. This is evidence of a
transient dependency-access failure, not a journey failure; the original log
does not identify the underlying HTTP response. A build-setting edit had
invalidated the combined Rust/Gradle/web cache, forcing fresh downloads.

All compiler lanes now separate repository downloads from compiled outputs:

- `cache-cargo-downloads` keeps registry indexes, crate archives and Git object
  databases, not duplicate extracted sources, credentials or build outputs.
- `cache-gradle-downloads` keeps module artifacts/metadata and wrapper
  distributions, excluding module locks and GC state. APK and JVM builds use
  this same action; transformed jars and compiled Gradle scripts are rebuilt.
- Exact download keys identify each job's dependency inputs. Restore prefixes
  prefer that job's previous set, then another job's compatible downloads.
  Separate exact keys prevent the first, smaller job from permanently owning
  a larger job's immutable cache entry. Compatibility includes OS/architecture
  and Cargo toolchain or Gradle wrapper identity. Gradle keys never depend on
  Rust/npm changes. Compiled-output caches remain lane-specific and exact-key.
- Cache restoration never skips dependency resolution, builds or tests. Failed
  jobs do not publish caches. Missing downloads still fail normally; caches
  reduce network exposure but are not a retained, offline dependency snapshot.
  GitHub can evict caches, and the new cache namespaces initially need seeding.

`dependency-cache-workflow.test.mjs` checks the actual workflow/action YAML,
including independent manifest changes, compatible reuse, incompatible toolchain
and runner changes, job key separation and runtime-only consumer isolation.
No build retries, journey deadlines or application behavior changed.
See [Cargo's cache layout](https://doc.rust-lang.org/cargo/guide/cargo-home.html),
[Gradle cache reuse](https://docs.gradle.org/current/userguide/dependency_caching.html),
and [GitHub cache matching](https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching).

## Emulator Resource Policy

- Build application artifacts once in `build-release-apps`; native and
  Chrome-on-Android consumers must verify and use that immutable bundle. Do not
  compile another web/WASM copy or restore application build caches in a test
  consumer. A small host fixture compiler is a separate, explicit dependency.
- Use `.github/actions/setup-e2e-android` for emulator consumers. It installs
  runtime packages only and removes preinstalled NDK, platform SDK, build-tools
  and CMake directories on disposable GitHub-hosted Linux runners. Cleanup
  refuses local/self-hosted machines, unexpected SDK roots and symlink targets;
  producer jobs must not use this action.
- Record filesystem free space around SDK cleanup/install, before boot and after
  tests, including failed tests. These use filesystem statistics, not recursive
  directory walks. Only post-test diagnostics request allocated workspace/SDK/AVD
  sizes, with a shared five-second scan budget. Failed measurements are explicit
  unknowns, not zero bytes or job failures; cleanup/safety errors remain fatal.
  Read the job summary and JSON logs before attributing exhaustion to app growth
  or the runner provider. Preserve image identity and input sizes in comparisons.
- Keep fixture inputs bounded and explicit. Dependency changes belong in shared
  setup and workflow regression tests, not another copy of a job recipe. Disk
  exhaustion is fatal: do not shrink test coverage, extend deadlines or rerun
  until a roomier runner happens to pass.

GitHub currently documents 14 GB SSD storage for standard public-repository
Ubuntu runners, but this does not establish a recent reduction in capacity:
[hosted runner specifications](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
Use the new footprint measurements to decide whether cleaned-up jobs need more
capacity. Self-hosted emulator capacity should use isolated, disposable VMs with
KVM, bounded concurrency and no development/production credentials or network
access. Keep untrusted public-PR jobs on GitHub-hosted workers; do not run them
on a persistent development server. See GitHub's
[self-hosted runner security guidance](https://docs.github.com/en/actions/reference/security/secure-use).
No runner migration is part of this change.

### Chrome's Google Services Dependency

Release run `42272544617` (`2026-11-06.1`, commit `85bd4b3d`) failed only
`android.chrome.live-feed-network-recovery`; ordinary CI and the other journey
lanes passed. The emulator had about 96 GB free before boot. At 18:52:43 UTC,
Android killed `com.google.android.gms.persistent` for a boot-time
`SIM_STATE_CHANGED` broadcast ANR, then killed Chrome because it depended on
that process's `FontsProvider`. The harness swallowed the closed-CDP error and
spent the rest of its 90-second initial-METAR deadline polling a dead browser.
This was neither an Aerobag reconnect failure nor another disk exhaustion.

Hosted and local qualification now explicitly set
`AEROBAG_E2E_DISPOSABLE_CHROME_EMULATOR=1` for their disposable Chrome emulator.
The harness disables Play Services for user 0 and verifies the exact package is
disabled before launching Chrome. It first disables the known unrelated Google
clients described in the November 11 investigation below; leaving those clients
running without their dependency causes retry/notification storms. The November
15 follow-up also isolates System Intelligence's model downloads and suppresses
OS notification banners, verifying SystemUI's applied policy before launch.
The Google APIs image supplies Chrome, but
this local-fixture networking test needs no Google services. The switch refuses
physical devices; ordinary interactive runs leave services untouched. It leaves
the disposable AVD disabled until deletion: never enable it for a personal AVD.
Application code, browser networking, assertions and deadlines are unchanged.

A narrower `AndroidDownloadableFontsMatching` browser flag was investigated and
rejected: stopping Play Services before launch still blocked Chrome's native UI
through Google providers. Do not restore that flag as an equivalent isolation.
The old image's compositor GPU subprocess also crashed in both failing and
passing runs; it was not the recorded reason Android killed the browser.

Live-feed waits now use the shared observer without swallowing transport or
evaluation failures. Valid pending states remain retryable observations; errors
are terminal, and genuine timeouts retain and print the last observed state.
Controlled regressions failed before the fixes and cover setup ordering,
physical-device refusal, failed/unverified isolation, browser death while a CDP
request is pending, page exceptions, normal convergence and timeout diagnostics.
Workflow guards require the same isolation in hosted and local qualification.

Focused verification used the failed release's verified immutable web bundle
and fixture, a fresh API 34 Google APIs r14 emulator and its Chrome
`113.0.5672.136`: METAR v1, SSE v2, offline/backoff interruption, and recovered
v3 all passed on the first launch. Current-manifest requests remained zero.
The existing active-EventSource metric was null, so this run does not establish
a connection-count bound. Evidence is in `/tmp/aerobag-e2e-42272544617`.
This local result does not change the failed hosted qualification of the old
tag; qualify a new revision containing the harness fix before promotion.

### Chrome Notification Onboarding and SurfaceControl

The November 8 scheduled run `42497788611` on `b50db10e` failed the same Chrome
journey after Google Services isolation succeeded. The screenshot showed
Chrome's notification onboarding, logcat showed repeated compositor GPU
SIGSEGVs, and `Runtime.evaluate` timed out during the initial METAR wait.
All 16 other jobs passed, and disk space was about 96 GB. Run `42292921491`
also exposed this unresolved startup problem; the intervening passing run
`42387791541` did not establish that the earlier fix had addressed it.

On a disposable API 34 Google APIs r14 emulator with Chrome `113.0.5672.136`,
the GPU crash loop reproduced on `about:blank`, without Aerobag. Four fresh
Chrome profiles separated permission from rendering: default settings and
notification permission alone each produced six GPU crashes in an eight-second
diagnostic observation; disabling `AndroidSurfaceControl`, with and without the
permission, each produced zero. Disabling SurfaceControl alone left the prompt.
The observation window was an experiment, not a new readiness delay. The old
journey could also pass locally despite six crashes, so a passing rerun alone
does not establish a healthy browser or prove which fault caused the hosted
CDP timeout.

`AEROBAG_E2E_DISPOSABLE_CHROME_EMULATOR=1` now also grants and verifies
`POST_NOTIFICATIONS` for the selected Chrome package and disables only
`AndroidSurfaceControl`. It does not disable GPU rendering. Both hosted and
local qualification opt in; ordinary device runs leave permissions and rendering
defaults untouched, and the opt-in still rejects physical devices. Chrome's
[notification controller](https://chromium.googlesource.com/chromium/src/+/refs/tags/113.0.5672.136/chrome/browser/notifications/android/java/src/org/chromium/chrome/browser/notifications/permissions/NotificationPermissionController.java)
checks the Android permission independently of first-run flags. The
[SurfaceControl feature](https://chromium.googlesource.com/chromium/src/+/refs/tags/113.0.5672.136/gpu/config/gpu_finch_features.cc)
controls the failing presentation path. Reevaluate this scoped workaround when
upgrading the emulator's bundled browser.

Startup now launches a blank page, selects that exact CDP target, and requires
a visible-page animation-frame response before navigating to Aerobag exactly
once. Previously the Android intent loaded Aerobag and CDP loaded it again.
Target activation, permission verification, frame evaluation and navigation
errors fail immediately. Existing bounded browser-only launch attempts never
load the application; no new retries, sleeps or extended deadlines mask a
journey failure.

Five new controlled regression cases failed before the fix and now pass. They
cover selected-package permission verification, failed grants, scoped flags,
held frame readiness, and failed readiness/navigation without application
retries. All 332 focused harness/input/workflow tests passed. Real recovery
verification uses the retained, verified `85bd4b3d` immutable web bundle and
fixture: app source under `ui`, `crates` and `product` is identical to failed
revision `b50db10e`; only the harness is changed. METAR v1, SSE v2, offline
backoff interruption and recovered v3 passed with zero compositor crashes and
zero current-manifest requests. Evidence is under
`/tmp/aerobag-chrome-hardening-nov8`. The existing null EventSource-count metric
still does not prove a connection-count bound. This is local verification, not
a new hosted qualification result.

### Late Android Theme Publication

The next push, run `42512483374` on `2c780eb5`, passed ordinary CI, fixtures,
and the other journey lanes but again failed Chrome recovery. This time neither
notification onboarding nor compositor crashes were present. At 19:11:04 UTC,
SystemUI began creating its wallpaper-color overlays; Aerobag navigation began
at 19:11:08. Overlay publication changed `CONFIG_ASSETS_PATHS` at 19:11:11,
Chrome's activity was recreated at 19:11:13, and its page CDP socket closed.
No live-feed request had reached the fixture. A plain `data:` page reproduced
the same socket closure when a theme overlay was enabled, without Aerobag.

Boot completion and the final display cutout precede this asynchronous theme
work. Disposable Chrome setup now waits for the pinned API 34 SystemUI producer
to finish creation/deferred evaluation and for all three fabricated overlays
(`neutral`, `accent`, `dynamic`) to appear in the registry. Registered-but-disabled
overlays count: readiness is completed publication, not a particular color choice.
The registry update still precedes configuration delivery, so setup then uses
Android's broadcast barrier with both looper and application-thread flushing.
This drains already-queued notifications before Chrome starts. It is not a
global broadcast-idle wait, a repeated stable-sample test, or a fixed delay.

The relevant Android 14 owners are
[ThemeOverlayController](https://android.googlesource.com/platform/frameworks/base/+/android-14.0.0_r1/packages/SystemUI/src/com/android/systemui/theme/ThemeOverlayController.java),
[OverlayManagerService](https://android.googlesource.com/platform/frameworks/base/+/android-14.0.0_r1/services/core/java/com/android/server/om/OverlayManagerService.java),
and [ActivityManagerService](https://android.googlesource.com/platform/frameworks/base/+/android-14.0.0_r1/services/core/java/com/android/server/am/ActivityManagerService.java).
The setup gate shares the existing named startup budget across observation and
barrier delivery. Missing publication retains the last producer/registry state;
ADB errors, unsupported barriers and incomplete barrier output fail setup. No
application launch or journey retry occurs after a failed gate. Physical-device
runs do not query or require the emulator theme contract.

Two controlled regressions failed before the gate was added: held theme
publication allowed setup to return, and a failed readiness check was ignored.
Additional tests cover partial/exact overlay identities, disabled registration,
pending/deferred producer work, bounded timeout diagnostics, query/barrier errors,
and integration before the browser launch/retry loop. All 339 focused tests
pass. Investigation evidence and the exact failed run's verified app bundle and
materialized fixture are under `/tmp/aerobag-chrome-theme-nov8`.

### Chrome Startup Observation Evidence

The November 9 scheduled run `42687670447` on `9f003958` failed only Chrome
recovery. Theme publication and its configuration barrier completed before
launch, and the fixture received one event-stream, version, and METAR-state
request. A `Runtime.evaluate` request then exceeded its three-second command
deadline during the initial METAR wait. The retained screenshot showed a
location-permission dialog, not notification onboarding. There was no recorded
compositor crash or browser activity recreation during this failure.

The exact app bundle and fixture both passed locally, including immediately
after a fresh emulator boot. A separate minimal page remained responsive with
the location prompt open; the app also passed with sixfold CPU throttling.
These experiments do **not** establish the timeout's cause or prove it fixed.
Evidence is retained in `/tmp/aerobag-ci-42687670447` on the investigating host.

Two harness gaps are addressed without changing command/journey deadlines or
retrying application actions. Disposable Chrome runs explicitly deny geolocation
for the fixture origin before navigation: this network journey needs no GPS and
must not inherit an unattended permission choice. Personal-device runs retain
their existing permissions. Permission-setup failure is terminal.

Failure capture previously tried to dump `org.aerobag.app`, which is not running
in the Chrome lane, and queried a native semantic driver that was never started.
It now targets the selected browser package and skips those native-only reads.
`failure.json` records the initiating error, observation diagnostics, fixture
request counts, and the last twenty debugger commands with duration/status.
Command payloads are not recorded. Native app failure capture is unchanged.
This evidence is needed to distinguish a slow/blocked browser from an application
startup stall if the timeout recurs; do not describe another passing run alone
as a root-cause fix.

Five controlled regression cases failed before these changes and passed after;
all 365 focused runtime, input, diagnostic, workflow and foundation tests pass.
The hardened journey passed with the exact failed run's app bundle and fixture
on a fresh emulator. Deliberately blocking a page evaluation still failed at
three seconds, retained `failure.json`, and captured a `com.android.chrome`
stack rather than reporting a missing native app. The full hosted suite has
not been rerun as part of these local results.

### Unresolved Chrome Renderer Timeout (November 10)

Run `42730642416` on `418739ba` passed all native Android lanes, desktop web,
ordinary CI and fixtures. Only `android.chrome.live-feed-network-recovery`
failed: its fortieth CDP command, a `Runtime.evaluate` status read, exceeded
3,000 ms during initial METAR readiness. The fixture had served one event stream,
version and state. Previous probes took 5-145 ms. There was no recorded browser
death, compositor crash or theme-driven activity recreation at this failure.
The retained screenshot showed the startup shell, not a location prompt.

**The cause remains unconfirmed.** A passing local recovery run is not a fix.
The previous hardening removed other demonstrated failure modes; it did not
resolve this one. The retained `threads.txt` describes Chrome's parent, not its
page renderer, and terminal observation errors discarded the preceding states.

Local profiling used the exact verified failed app bundle and pinned fixture,
Chrome 113 on the API 34 Google APIs r14 image, with the emulator/harness pinned
to four host CPUs. An ordinary run had a 1,177 ms renderer task, with 757 ms of
CPU-profile samples attributed to `FlightPlanWorkspaceLayout.measure()` at
mount; the corresponding status read waited 1,120 ms. Threefold CDP CPU
throttling produced a 1,558 ms task but still passed. A separate timeline showed
a 912 ms task containing 438 ms of layout (1,149 dirty objects) and 167 ms of
style calculation. The hidden flight-plan page's synchronous size read forces
pending document layout; attributing that whole cost to flight-plan arithmetic
would be misleading. These observations identify a performance lead, not proof
of the hosted three-second stall. No application layout change is made here.

The Chrome journey now records startup through a separate **browser** CDP
connection when an artifact directory is configured. It stops at initial METAR
readiness or the original failure, without rerunning navigation or probes. The
4 MiB continuous trace buffer includes renderer/worker tasks, layout and V8
events, but not debugger attachment, CPU sampling or network interception.
Capture has a 15-second total diagnostic budget and a 16 MiB output limit.
`chrome-startup-trace.json` and `chrome-startup-trace-status.json` report capture
success, explicit data loss, or an error; diagnostic errors do not replace the
journey error. All application/command deadlines and assertions are unchanged.
Terminal observation errors now retain the same bounded state history as normal
observation timeouts, preserving their cause and failing without retries.

The missing-history and pre-navigation-capture regressions failed before the
changes. All 830 harness tests pass. Real emulator verification with the exact
failed bundle passed METAR v1/v2 and offline/backoff recovery to v3, producing a
1.72 MB startup trace without data loss. A separate deliberately injected
four-second renderer evaluation still failed at the unchanged three-second
command limit; its 0.86 MB trace retained an in-flight renderer `EvaluateScript`
through the failure, and `failure.json` retained the preceding status and probe count.
This synthetic fault validates diagnostics, not a reproduction of the app defect.

Local evidence lives under `/tmp/aerobag-ci-42730642416`. The next hosted failure
must be interpreted using the trace plus observation history before proposing
another app or emulator workaround. Do not mark this issue resolved merely
because a subsequent run passes.

### Chrome Startup Contention (November 11)

The push run `42746420443` passed, but scheduled run `42861596245` on the same
`1b6e9245` revision failed the Chrome journey again. All native Android and
desktop web lanes passed. Its new Chrome trace captured a renderer task taking
3,223 ms of wall time but only 124 ms of thread CPU. Layout accounted for
1,197 ms wall / 42 ms CPU. This was not three seconds of Aerobag JavaScript work.
The successful hosted run's longest renderer task was 423 ms.

During the failed startup's ten-second window, logcat recorded 97 unavailable
Play Services errors from YouTube and Messages, plus 37 repeated-notification
suppression messages. Local fresh boots also identified Gmail, YouTube Music
and Google Search retrying their disabled service dependency. These are not
part of the local-fixture browser journey.

A controlled investigation used the failed immutable app bundle and fixture,
fresh API 34 Google APIs r14 AVDs, Chrome 113, two guest CPUs and four host CPUs.
Both Chrome and Perfetto scheduler traces were captured. Single-sample results
(not a statistical estimate of the hosted failure rate):

- Previous isolation, default 1.5 GiB RAM: longest renderer task 2,200 ms wall /
  67 ms thread CPU. The scheduler attributed 1,441 ms to runnable waits, 485 ms
  to uninterruptible kernel waits, 158 ms to sleeping and 116 ms to running.
  Scheduler running time and Chrome's thread clock are different measurements.
- Disabling YouTube and Messages first: 1,175 ms wall / 60 ms CPU. Other Google
  clients continued the retry pattern, so this was incomplete isolation.
- Disabling all five identified clients first: 837 ms wall / 59 ms CPU.
- Keeping the old isolation but doubling RAM to 3 GiB: 1,197 ms wall / 54 ms CPU.
  Extra memory alone did not remove the background clients or their retries.

The harness now disables the exact installed packages for YouTube, YouTube
Music, Messages, Gmail and Google Search before disabling Play Services. Each
disablement is verified before proceeding; command failures or inexact package
matches stop setup. Optional absent clients are skipped, not guessed by prefix.
This remains restricted to explicitly disposable emulators, with physical
device refusal. Chrome, SystemUI, input, rendering, application code, memory
allocation and all journey deadlines/assertions are unchanged. No new sleep,
readiness heuristic or retry was added. Both hosted and local qualification
already use this same setup owner.

The ordering, absent/exact-package matching and failed-client verification
regressions failed against the old implementation. The focused runtime suite
passes all 29 tests. A fresh emulator run using the production harness change
and the unchanged failed-CI app bundle passed initial METAR v1, SSE v2, offline
interruption and recovery to v3 on its first launch. Its longest traced startup
task was 317 ms; the initial React/layout task was 283 ms wall / 54 ms CPU.
Evidence, including the unchanged failed app bundle and
kernel traces, lives under `/tmp/aerobag-ci-42861596245`.
This removes a demonstrated source of emulator contention; it does not prove
that every hosted renderer timeout is eliminated. Keep the startup trace and
inspect the next hosted run rather than declaring success from a passing rerun.

### Chrome Optimization Model Downloads (November 15)

Scheduled run `43735418590` on `ebc9317e` failed only the Chrome recovery lane
(plus its aggregate gate). Native Android, including winds-aloft, and desktop
web passed. The initial METAR observation's `Runtime.evaluate` exceeded its
unchanged three-second command deadline. The retained trace shows a renderer
task from 16:38:39.990 to 16:38:43.342 UTC: 3,352 ms wall / 145 ms thread CPU.
This again indicates waiting or contention, not three seconds of script CPU.

Logcat identifies six Chrome background downloads followed by six utility
processes unpacking `model-info.pb` and `model.tflite` at 16:38:38.8–41.2 UTC,
overlapping the stalled renderer. Chrome 113's
[prediction manager](https://chromium.googlesource.com/chromium/src/+/113.0.5672.136/components/optimization_guide/core/prediction_manager.cc)
creates this downloader only when `OptimizationGuideModelDownloading` is
enabled; its
[download manager](https://chromium.googlesource.com/chromium/src/+/113.0.5672.136/components/optimization_guide/core/prediction_model_download_manager.cc)
launches a utility unzipper for each model. These external downloads are
unrelated to the local-fixture journey. Digital Wellbeing also showed a missing
Play Services notification, but this investigation did not establish it as the
cause and does not add another package to the disable list.

Fresh API 34 Google APIs AVDs with Chrome 113, two guest CPUs, four host CPUs
and the verified failed app/fixture bundle confirmed the baseline launches
six model-unpacking processes. Disabling only `OptimizationGuideModelDownloading`
removed those processes and their model-file operations; the trace metadata
verified that Chrome consumed the flag. Both real journeys passed METAR v1,
SSE v2 and offline/backoff recovery to v3. Their longest renderer tasks were
956 ms / 51 ms CPU before and 629 ms / 57 ms CPU afterward. These single samples
demonstrate removal of the external work, not reproduction or elimination of
every three-second timeout. The hosted trace lacks scheduler attribution, so
the precise share of the stall caused by those processes remains unproven.

The harness applies that one feature override only to disposable emulators,
in the same switch as the existing SurfaceControl workaround. Page networking,
application bytes, assertions, deadlines and physical-device behavior are
unchanged. The configuration regression fails before the change and all 30
focused runtime tests pass afterward. Evidence is retained under
`/tmp/aerobag-ci-43735418590`; inspect subsequent hosted traces before claiming
the broader contention problem is solved.

### Chrome Notification and System Intelligence Contention (November 15)

The successful follow-up on `63b525f9` still had a 2,284 ms renderer task. Local
Chrome and Perfetto scheduler traces investigated the remaining wait with the
same immutable failed-run app and fixture, fresh API 34 Google APIs r14 AVDs,
Chrome 113, two guest CPUs and four host CPUs. These emulator boots actually
allocated 2.5 GiB RAM, overriding the configured 1.5 GiB minimum.

One 1,478 ms renderer task spent 785 ms runnable but waiting and 464 ms in
uninterruptible kernel waits. In that interval SystemUI's render thread and the
software graphics composer used 1,264 ms CPU combined. Chrome, Settings Services,
Digital Wellbeing and Dialer still posted high-importance missing-service
notifications; the visible heads-up banners were a concrete rendering workload.

A controlled on/off/on experiment replayed the same Settings Services
notification on the same running emulator. Combined SystemUI render-thread and
graphics-composer CPU in each eight-second observation window was 6,815 ms,
252 ms and 1,911 ms respectively. Producer logs confirmed banners in both
enabled windows and none when disabled. These observation windows belong only
to the diagnostic experiment, not journey readiness. The different enabled
costs also show why this is evidence of a removable workload, not a uniform
speedup estimate.

Disposable setup now writes and reads back `heads_up_notifications_enabled=0`
before disabling services. Before launching Chrome it also observes the latest
applied-policy event from SystemUI's `NotifInterruptLog`. Android 14's
[notification interruption owner](https://android.googlesource.com/platform/frameworks/base/+/android-14.0.0_r1/packages/SystemUI/src/com/android/systemui/statusbar/notification/interruption/NotificationInterruptStateProviderImpl.java)
handles the setting asynchronously; the settings write alone is insufficient.
Missing or enabled producer state times out with diagnostics, while command
errors stop immediately. An older disabled event cannot mask a newer enabled
event. This diagnostic contract is specific to the pinned emulator image.
Notifications still post and Chrome retains its notification permission.

With banners suppressed, another fresh trace identified Android System
Intelligence (`com.google.android.as`) installing a downloaded 38.5 MB caption
model and fetching text-classifier packs during startup. Its `superpacks-task`
worker used 545 ms CPU during a 1,585 ms renderer task. Disabling this exact
optional package stopped its process and model installation; the next fresh
journey passed with a 291 ms longest task. The package now joins the existing
verified background-client isolation list. Prefix matches such as
`com.google.android.as.oss` are deliberately excluded. System Intelligence's
caption and text models are unrelated to this local-fixture browser journey.

Controlled regressions failed before the changes and all 36 focused runtime
tests pass afterward. They cover setup/producer ordering, latest-policy state,
missing state, terminal query errors, exact package matching and device guards.
The combined production setup passed the complete recovery journey on another
fresh emulator: initial METAR v1, SSE v2, offline/backoff interruption and
recovered v3, with zero current-manifest requests. SystemUI acknowledged disabled
banners before navigation, System Intelligence was verified disabled and its
model worker was absent. The longest renderer task was 579 ms wall / 53 ms
thread CPU; most competing CPU belonged to Chrome and its graphics pipeline.
Application code, browser networking, journey assertions and deadlines remain
unchanged; this setup applies only to explicitly disposable emulators. Evidence
and experiment scripts are retained under `/tmp/aerobag-startup-hardening`.
The measurements demonstrate removal of these two workloads; single startup
samples do not establish a hosted timeout rate or eliminate every source of
renderer scheduling delay.

## Cheap working-tree preflight

The November 14 scheduled run `43612446299` on `dcd2c94a` failed only
`shared.winds-aloft-navkv` in Android shard 2. Before the fetch click, an unrelated
altitude calculation disabled `FETCH MODEL · 12.1 MIB`. The journey interpreted
any disabled button or changed label as request completion, so the transition
correctly rejected that already-true postcondition without delivering input.
The screenshot still showed no ready forecast, the no-wind selection and
`Calculating…`; this was not evidence of a forecast request or download failure.

Fetch completion now requires core's explicit requested/downloading/installing
feedback (`RETRY FETCH`, `FETCHING MODEL`, `INSTALLING MODEL`) or an installed,
selected forecast. Download readiness and automatic selection remain separately
required. Disabled controls and fetch-size metadata changes are retained as raw
diagnostics, never accepted as acquisition feedback. Action readiness, physical
input revalidation, request/resource deadlines and application code are unchanged.
`wind-forecast-selection.test.mjs` runs the real journey runtime and transition
runner on both platforms, controlling the pre-input calculation/metadata race,
lost clicks, acquisition phases, missing downloads/selection and read failures.
Eight regression cases failed with the previous helper; all 24 now pass,
including terminal rejection if the control is still disabled at input. This
repairs the false completion assertion, not the planner's background calculation
or its policy of disabling controls during that calculation.

The November 4 follow-up run `41895877071` on `665e3617` failed three emulator
jobs before their tests: the newly added diagnostic `du` scan of the preinstalled
SDK exceeded 60 seconds and aborted cleanup. Later reports showed about 90 GB
free, so these were diagnostic failures, not disk exhaustion or application
failures. Other Android jobs and the web journeys passed.

Setup and pre-boot reports now read only filesystem statistics. Recursive size
scans run after tests, bounded by one five-second budget for all paths, without
retries. A timeout skips remaining scans; missing/failed `du`, malformed output,
filesystem-stat errors and summary-write errors are reported without stopping
cleanup or turning successful tests red. Failed cleanup and unsafe cleanup
targets still fail. A controlled timeout reproduced the old cleanup failure
before the fix; tests cover cheap default reports, shared scan budgeting, unknown
size reporting, real temporary-directory cleanup despite diagnostic failures,
fatal cleanup errors and a real CLI invocation without `du`. Workflow guards
keep recursive scans out of setup and pre-boot paths. No app code, journey
assertions or journey deadlines changed.

The November 4 scheduled run `41876558549` failed only
`android.chrome.live-feed-network-recovery`, before Chrome or Aerobag launched:
the emulator had 4,934.70 MB free but required 7,372.80 MB for userdata. The same
commit (`0e086479`) passed in run `41768431544`; both restored the identical
519,799,185-byte compressed Chrome build cache. The passing job used Azure
centralus image `20261101.360.1`; the failure used AWS us-east-1 image
`20261018.96.1`. We lacked comparable pre-boot disk accounting, so cannot assign
the exact baseline difference. This is not evidence of a new application
regression or a reduced GitHub allocation.

The Chrome job's July-era independent Rust/WASM build had missed the August
immutable-app migration. It now consumes the same verified web build and
materialized publication as the shared journeys, serving the scripted live feed
through the existing static fixture server. All emulator consumers share the
runtime setup and disk accounting described above. Local source-build mode
remains available; a missing requested bundle fails instead of falling back to
compilation. Application code, journey assertions and deadlines are unchanged.

New workflow/input regressions failed before the change. All 352 focused
workflow/harness tests and four disk safety/accounting tests passed. The real
Chrome-on-Android journey passed on a fresh Google APIs emulator using the
failed run's exact immutable bundle and fixture: METAR v1, SSE v2, interrupted
offline reconnect backoff, then recovered v3, with zero current-manifest requests.
Existing active-EventSource instrumentation returns null in both the prior
hosted run and this local run; this does not newly prove a connection-count
bound. Investigation artifacts are under `/tmp/aerobag-e2e-41876558549`. This is
focused verification, not a new hosted E2E qualification or a measurement of
reclaimed disk space on a hosted runner.

The November 2 scheduled run `41511095654` on `7ee9ca27` failed before
`android.map-follow-ctr-gesture-smoke` started: SDK installation exhausted the
runner's disk while unpacking NDK `26.3.11579264` (`No space left on device`).
Other journey jobs passed. The native smoke lane still installed Android build
tools, generated a signing key and restored app-build caches, despite consuming
immutable APKs built by `build-release-apps`.

APK-consuming jobs now install only platform-tools, the emulator and their
system image. Android compilation targets, NDK/build-tools, signing and app-build
caches belong to the producer job. Native smokes retain the host Rust toolchain
because their package-only fixture server builds `service-bulletin-contract`.
They also verify the downloaded app bundle before running it, as the shared
journey jobs already do. The SDK installer still treats disk exhaustion as a
fatal error, not a reason to retry; journey behavior and deadlines are unchanged.

Workflow regressions rejected the previous dependency sets in all three APK
consumer jobs. They require runtime-only SDK dependencies, no signing/build
configuration or app-build caches, verified immutable APK inputs, and the host
fixture compiler. All 336 focused workflow/harness tests and 13 installer/bundle
tests passed. The unchanged map-follow/CTR smoke passed using the failed run's
verified APKs, pinned compact publication and a fresh AOSP ATD emulator with a
runtime-only SDK (no NDK, build-tools or platform SDK). The initial local attempt
was stopped during display initialization on a reused AVD; the fresh AVD
initialized and ran without intervention. This is focused verification, not a
complete hosted E2E rerun. Investigation artifacts are retained under
`/tmp/aerobag-e2e-41511095654`.

The October 30 scheduled run `41085733398` on `8cd26da2` failed only Android's
`shared.receiver-replay` journey. Its 15-second radar observer saw the newest
frame and blank repeatedly; the older frame landed just after the deadline.
Radar queries themselves generally took less than a millisecond in core, but
waited roughly 0.3-2 seconds in the background queue behind vector/terrain work.
Both receiver images were local 137-byte PNGs; this was not a network wait or
missing history. Replay deliberately uses its historical transport clock and
suppresses host-clock radar deadlines. A queued query can skip the one-second
older-frame interval while the transport continues advancing.

The receiver journey now seeks while paused to the middle of each known phase
in the synthetic two-frame fixture. Each seek must land the requested cursor
AND the expected painted frame within the existing six-second action deadline.
It then plays and verifies that the cursor advances. Coverage is named
`receiver.radar-replay-clock` and `receiver.playback-advances`, not a realtime
frame-rate guarantee. `shared.nexrad-frames` still checks realtime animation,
hold and resume without changes. No application code or deadline changed.

A controlled two-second render schedule reproduced the original 15-second
timeout before the change. Fourteen web/Android model cases cover delayed
pixels, lost seeks, failure to pause, held-latest output, absent tiles, wrong
history and a frozen transport clock. All 775 harness tests passed. The changed
journey also passed in headless Chrome and a fresh Google ATD emulator using
the failed run's exact web/APK builds and fixture; Android's two seek-to-painted
responses were 348 ms and 234 ms. The first local web invocation accidentally
used an older local bundle and failed loading the receiver trace; the retained
build run is the applicable result. Artifacts are under
`/tmp/aerobag-e2e-41085733398`. This fixes the sampling-dependent assertion, not
the observed Android rendering/queueing cost; it is not a complete E2E rerun.

The October 27 main run `40560759052` on `003195d1` passed the previously failing
slider and status-badge journeys, but failed `android.plate-first-render-smoke`.
The KPLU RNAV 35 asset loaded from its installed ZIP in 15 ms; nevertheless the
plate stayed gray for the full 60-second pixel check, with no viewport readiness
projection. The retained APK passed a local rerun, which is not a causal fix.

A controlled Compose regression reproduces a real initialization race consistent
with those artifacts: deliver image-driven viewport initialization and physically
select the already-selected folder tile before the next frame. Selection clears
the viewport; Compose observes `null -> null`, so the keyed `LaunchedEffect` does
not run again. The regression was red with the original initializer. The old
source-string check for `viewport` in the effect's keys could not catch this.

The plate owner now resolves a ready image's default viewport synchronously for
drawing, readiness and input, and preserves that default in the parent at commit
time with `SideEffect`. Tests also cover image/surface arrival in either order,
reset after an intervening frame, and retained pan/zoom across unmount/remount.
E2E builds log image dimensions, surface dimensions, folder state and viewport
readiness on lifecycle changes, without logging each pan or enabling production
logging. The pixel assertion and its deadline are unchanged.

Local verification: all 14 focused Android resource/viewport tests passed, and
the rebuilt release-mode APK passed the unchanged first-render smoke on a fresh
Google ATD emulator using the pinned smoke publication. Red-test evidence and
the retained/fixed runs are under `/tmp/aerobag-plate-20261027`. This is focused
verification, not a new complete hosted E2E qualification.

The October 22 scheduled run `39796640094` on `e30884bd` failed before Android
shard 0 could start: the screenshot-analyzer prerequisite ran a system-wide
`apt-get update`, and the runner's unrelated Microsoft Ubuntu repository returned
HTTP 403. All other journey lanes passed. This was dependency setup, not the
October 21 radar contention failure; GitHub was still testing the old commit.

Both E2E screenshot consumers now use the same local composite action, selecting
Python 3.12 and installing a pinned Pillow wheel through pip. Its cache is keyed
by the requirements file, and setup verifies PNG decoding with the same Python
interpreter the harness uses. Workflow regressions reject APT in these jobs and
require shared setup before the consumers; both rejected the original workflow.
Dependency failures remain fatal. No journey is retried, skipped or given a
longer deadline. Other CI jobs that genuinely need OS packages still use APT.

The October 21 scheduled run `39617536579` on `e30884bd` failed the Android
NEXRAD resume transition. This was application contention, not a lost click:
ANIMATE became selected, but the first older frame became ready about 6.1 s
after input. The retained thread dump caught
`live_feed_cache_sync_catalog_in_session_json` deep-cloning JSON BTreeMaps and
strings while holding Android's session command monitor. During that journey,
31 catalog syncs took median 355 ms, p90 674 ms, maximum 1,275 ms. Repeated feed
updates made otherwise millisecond radar queries wait behind that work.

Core now retains immutable current, catalog and history manifest trees in
`Arc<Value>`; catalog snapshots/merges copy references rather than national
payloads. Ingestion and deltas replace trees, never mutate shared snapshots.
Three new tests were demonstrated red before the change: clone and merge must
preserve tree identity, and durable installation must not duplicate its state
tree for catalog metadata. Delta/full-state tests also verify an older snapshot
retains its original contents. These are ownership assertions, not flaky timing
thresholds, and no wire format or journey deadline changed.

The unchanged hosted APK passed locally, so a rerun alone was not causal proof.
Using that run's retained fixture, before/after local catalog-sync samples
(70 each) improved from median/p90 64/84 ms to 2/11 ms. The rebuilt Android
release APK passed the unchanged radar journey with a 196 ms resume response.
All 1,192 enabled core tests (28 ignored), six FFI tests,
13 Android radar tests and the wasm32 app check passed. This is focused evidence,
not a new hosted qualification or a full web journey run. Failure artifacts and
the local comparison were retained under `/tmp/aerobag-e2e-e30884b`.

The October 16/17 scheduled failures on `1b196720` exposed two different
boundaries. An Android plate choice changed `selected` between readiness and
native tap validation. Fixed-value closing pickers now declare `intent: "select"`:
identity, enabled state and physical reachability remain mandatory, but the
previous selected/checked state is not a precondition for selecting that value.
Toggle actions retain those guards. The real runtime/Android driver regression
rejects stale evidence before input, refreshes it, delivers exactly one tap, and
still requires both picker closure and the requested value. Disabled or changed
targets and lost clicks remain failures.

The radar failure selected ANIMATE promptly but kept painting the newest frame.
Controlled tests exposed two Android scheduling defects: adding core's relative
delay after rendering postponed the frame boundary, and awaiting an entire
prefetch batch blocked the animation loop. Android now obeys core's absolute
deadline (as web does), with separate, conflated prefetch work. Concurrent
prefetch/painting of one image shares its resource request. Controlled production
loop tests cover render delay, held IO, expired/blank/idle deadlines, coalescing,
errors, cancellation and shared image loads. Neither action nor animation
deadlines were extended.

Local verification used the retained October 17 publication fixture: the
approach journey passed on web and Android; the rebuilt Android release APK
passed the unchanged radar journey (resume-to-older-painted-frame: 1,777 ms).
The 709 harness tests and 13 focused Android radar tests passed. This is focused
regression evidence, not a replacement for full release qualification. E2E-only
radar logs now retain the chosen frame, absolute deadline and landing time.

The integrated preflight also exposed a scroll-helper model test whose 50 ms
wall-clock budget expired before its third synchronous focus sample. Scroll
ordering tests now advance a controlled clock, retaining exact bounded-failure
diagnostics without depending on host load. Production deadlines are unchanged.

Release `2026-10-14.1` (run `38613227107`) failed on two incomplete scroll
traversals, not an application timeout. On web, the STAR journey revealed KPAE
to inspect its invariant, then tried to click the CHINS5 header above the viewport.
The header's metadata existed, but its button was not reachable. Procedure-row
opening now explicitly reveals the identified button before taking fresh action
readiness. A controlled test runs the real transition runner with an offscreen
row and rejects lost clicks or unsuccessful reveals without replaying input.

On Android, the airway journey found MEDEA partway down V4's long exit list, then
searched downward to the end. Its separate twenty-swipe upward allowance was
spent mostly retracing the same rows, stopping before YKM and falsely reporting
absence. Exact-tag, prefix and predicate searches now share a beginning-first
sweep with the same total gesture budget. Only both real boundaries establish
absence; exhausting the traversal budget is a distinct diagnostic failure.
Controlled tests cover targets on either side of the starting offset, missing
targets, and budget exhaustion. Physical scroll completion still requires the
publisher's settled movement/boundary evidence; action deadlines are unchanged.

Android state-preserving reset/reload waits for local-document durability, not
just disappearance of the disclaimer. The October 11 main E2E run accepted the
disclaimer, stopped the process, then found the disclaimer back on restart.
Core's read-only persistence receipt reports the current document revisions,
completed revisions, pending writes and errors. Android publishes it through
the existing rendered index, off the input thread, including revision-only
snapshot refreshes. Receipts are keyed to the session/revision and cannot be
borrowed across replacement or remount. No storage bytes are exposed.

The restart boundary requires a receipt at least as new as the rendered startup
state and all observed documents saved. Missing/busy observations remain bounded;
storage errors fail before stopping the app. It never flushes, replays acceptance,
or waits an arbitrary grace period. After restart, loss of acknowledged acceptance
is an immediate application failure. `android-persistence.test.mjs` runs the real
runtime/driver with held save completions, stale receipts and failures. Core tests
hold the actual backend callbacks; Compose tests cover pending/replacement/remount.
These checks distinguish a synchronization mistake from real persistence loss.

Release `2026-10-13.2` (run `38340733771`) exercised that guard: Android failed
to rename `.core-settings-v1.json.pending` because the temporary file was gone.
Logs showed two bootstrap package-adoption callbacks nine milliseconds apart,
followed by concurrent native session initialization. Canceling the old startup
coroutine did not interrupt its synchronous JNI work; each session had a store
with its own lock but the same temporary filename. This was an application race,
not a reason to weaken or retry the durability barrier.

`RetainedRuntime` now serializes preparation and retirement off the UI thread,
rejects obsolete publication, and coalesces adoption by durable download ID
across effect cancellation/remount. Session retirement closes its document store
before replacement; late JNI callbacks fail rather than overwrite new settings.
Directory-wide storage locking covers rename and cleanup across store instances.
Controlled JVM tests hold startup and filesystem replacement, exercise successive
resets and shutdown, and reject retired writes. A Compose test unmounts/remounts
the adoption caller while startup is held. Keep the existing strict clean-install
and state-preserving restart journey as the end-to-end check.

An earlier release exposed a restart caller that stopped Android itself before
calling the guarded reload: cloud-client update simulation. Offline fixture
edits now run inside the managed restart's `whileStopped` phase, after durable
save acknowledgement and confirmed OS teardown, before replacement startup.
Never bypass the guard because the process is absent. The controlled update
test executes the real helper, driver, save barrier, launcher and lifecycle,
and verifies that save/stop/edit failures cannot proceed to a replacement.

Action readiness uses one rendered sample, followed by the driver's input-time
revalidation of process/revision, bounds, enabled state and reachability. The
same release saw Replay become ready at 2.755 seconds but fail the old three-
sample requirement at three seconds without sending input. Repeated matching
geometry is not an additional readiness guarantee. Controlled runtime tests
reproduce late readiness and retain failures for absent/disabled/unfocused
targets, rejected input and missing semantic results. JVM tests exercise the
actual driver's validation against focus loss, movement and owner replacement.
The existing readiness/response deadlines and one-action contract are unchanged.

Product surface coverage must inventory exposed controls, not every variant
retained in a compatibility wire enum. The October 11 release journeys failed
deterministically on both platforms because receiver integration retired the
Internet ADS-B debug control but the journeys still tried to enable it.
`product-surface-coverage.mjs` now reads the settings controller's exposed flag
list, and foundation tests check the settings journey's assertion table and
literal debug-control references against it. Retiring a control must update its
journey and coverage declaration together. The receiver-free map fixture checks
that traffic is absent from a ready layer chooser and projection; it does not
claim connected-receiver traffic coverage or enable archived debug state.

NEXRAD frame indices belong to the currently painted history, not a fixed
fixture-wide array. The next October 11 release passed the retired-control
checks, then failed Android's hold assertion when LATEST correctly changed
from index 1 of 2 to index 2 of 3. Holding latest must stay on a painted newest
frame through acquisition/expiry; it must not freeze an old index. Conversely,
resuming animation requires an older painted frame within the current history,
not merely a different index after history growth. Controlled tests in
`nexrad-animation-journey.test.mjs` reproduce both the false failure and the
false success through the real runtime, without sleeps or action retries.
Every observed older/blank/missing frame while held remains a failure even if
the final sample recovers. The bounded dwell and mode-selection checks remain.

Android progress input follows the same publisher-to-physical-input contract as
taps and scrolling. Protocol 33 reads a slider's current linear pointer range
and bounds in one published frame, validates the original process/revision,
then sends one physical tap. It never resolves an accessibility node or retries
an action. The September 25 run reached the replay slider but timed out in the
old synchronous tree/action round trip. `SemanticDriverObservationTest` forbids
tree access while exercising the real driver; `PlaybackInputTest` checks the
published mapping against physical input on the production controls, including
trace replacement and remount. Journeys still require the resulting rate/cursor.
Replay mutations use the retained session work queue, not main-thread calls
which can block behind live-feed installation. Raw replay operations require
the same explicit opt-in as other scheduled session work.

Scroll-owner discovery must distinguish absence from pending input readiness.
On the next September 25 run, the plate picker had drawn its first rows but its
popup window had not gained focus yet. Filtering that owner out reported an
immediate false end-of-list, without scrolling to AIRPORT DIAGRAM. Discovery now
chooses the frontmost visible owner, then waits for its published input readiness
and settled motion. It cannot select the covered page while a popup is pending.
`android-scroll.test.mjs` controls that ordering, including never-ready failure
diagnostics, actual absence, and transport errors. No sleeps, repeated gestures,
or longer deadlines are used.

Scroll traversal also permits a newly published boundary after input. The
September 27 scheduled run of `ce437082` received its service notices, but startup
warnings cleared while the /!\ popup was being scrolled. Its offset moved from
`0,0` to `0,164`, then the shorter list clamped to `0,0`. Requiring a different
final offset timed out even though the inbox button was visible and clickable.
Completion requires settled movement OR the owner's explicit boundary in the
requested direction. A dispatched gesture returns control to the caller to
re-read targets; it does not assert that the requested target was found. An
unchanged, still-scrollable surface remains a failure, as do disappearance and
transport errors. `android-scroll.test.mjs` replays this ordering (also when no
intermediate offset is sampled), and `DataStatusBadgeInputTest` clears warnings
during a physical drag on the production popup and clicks the resulting inbox.
Do not delay notification tests until unrelated live feeds finish loading, or
freeze the list to hide this legitimate dynamic-content behavior.

Before committing, run `/usr/bin/python3 tools/ci/cheap_preflight.py`. It works
with uncommitted changes and always runs the complete inexpensive suites:
fixture-free Rust tests/doctests and the hermetic service workload, Python tool
tests, web unit/type checks, Android JVM/static tests, all Node harness-contract
tests, actionlint, REUSE, Rust formatting, generated UI sources, fixture-contract
metadata, and diff checks. `--list` prints the exact commands. Rust core includes
the entire `ui_core_boundary` binary. Suite membership is shared with release
preflight, so adding a core UI action cannot bypass journey-coverage checks.

Preprocessor Cargo integration tests include `promotion_merge`: it invokes the
real Python activation controller and freshly built Rust merger on tiny generated
publication manifests. System-service/HTTP checks and app-byte validation are
stubbed; manifest selection, merging, channel symlinks, release endpoints and GC
roots are real. It covers promotion with a same-contract sunset plus a distinct
legacy contract, and confirms the merger still rejects unselected duplicates.
No downloaded fixtures, browser, emulator, or production access is needed.

Use warm target workspaces and tool caches. This command avoids web/WASM/native
app packaging, browsers/emulators, and external fixture replays. It does not
create release-qualification receipts. Every run retains its logs and has a
180-second execution deadline per phase; a timeout is a failure, not skipped
coverage. `--timeout-seconds` is an explicit override for cold setup.
Generated schemas, wires, conformance data and symbols are compared in temporary
paths first, before Android generation can overwrite stale checked-in files.
The run also fails if source files or HEAD change while checks are in progress.

Local preflights declare build/test dependencies and shared resources as typed
lane phases. Rust builds and doctests, plus Android's schema generation, acquire
the scheduler's `cargo-build` resource. Rust test phases use freshly generated
nextest binary/Cargo metadata instead of reentering Cargo's build lock. Android's
test phase skips schema generation only after its prerequisite succeeds. Keep
the generated-source comparison before any phase that can regenerate sources.
Python's real package-launcher tests also declare this resource: they deliberately
exercise cold Cargo builds, unlike the other Python tests which remain parallel.
The two Python phases retain separate JUnit files and verbose progress, and a
selection test checks that their union includes every ordinary Python test file
exactly once.
This retains one warm target cache without racing Cargo users within a run.
Unrelated phases and prebuilt tests remain parallel. The latency-sensitive
services lane still waits for all other lanes.

Queue time does not consume a phase's execution budget. `logs/phase-timings.jsonl`
reports queue time, execution time, required resources, exit status and individual
phase logs. Every predecessor has a bounded execution budget; failed phases block
their dependents and release resources, never retry. Other independent lanes
continue so their failures are retained too. This scheduler controls its own
lanes, not arbitrary builds or other preflight processes sharing the host/cache.
Controlled scheduler tests hold a build resource, prove unrelated work progresses,
and prove prebuilt tests overlap. Do not replace this with a longer lane timeout
or independent duplicate Cargo caches just to avoid lock contention.

The local services lane includes the ACS workload's latency assertions, so the
shared lane runner executes it exclusively after joining the other lanes. Do not
benchmark its requests against concurrent preflight Rust/Kotlin compilation or
weaken its limits to tolerate that contention. This only isolates the current
run's lanes, not other developers' processes on the host. Workload request
deadlines cover headers and response bodies and report the method, path, and
stalled phase without authentication headers or query credentials.

The Node harness contracts also have a standalone ordinary-CI job. They run
without waiting for the web build or launching a browser. The full release
preflight retains all ordinary-CI checks, including app builds and startup smoke.

Streaming fixture proxies must propagate cancellation in both directions.
`cloud-proxy.test.mjs` uses tiny local HTTP servers and explicit connection/data/
close handshakes to exercise reloads, aborts before headers/during uploads,
upstream failures, and intact ordinary responses. A completed GET request is
not the end of its SSE response. The cloud fixture once kept abandoned upstream
streams alive across browser reloads, filled the real server's four-connection
account quota, and caused reconnects to receive 429s. Test that disconnects
release the upstream slot without waiting for a heartbeat; do not raise quotas
or journey timeouts to conceal leaks. Separate Chrome peers must also use
separate netlogs, never overwrite the main browser's inherited netlog. The
account-upgrade journey retains peer network errors and individual netlogs.

Cloud linking has two independently required outcomes: prompt rendered
"Linking Sync Account" feedback (or an already linked account), and completed
provider verification. Keep the former under the normal UI response deadline
and the latter under the existing cloud consistency deadline. A local ACS root
read once took eight seconds while the UI correctly reported pending work;
that does not justify a longer UI deadline or treating pending work as success.
The controlled peer tests delay verification, withhold visible feedback, keep
verification pending forever, and inject a provider rejection. Each path sends
one action, and failures retain the actual rendered state.

Main journeys and independent cloud browser peers share `first-use-startup.mjs`.
Accepting the disclaimer is not the end of startup: wait for the introduction
decision, dismiss its rendered Close control unless the journey tests the tour,
and only then navigate. An already accepted disclaimer must not skip an
outstanding introduction. Controlled helper tests cover delayed decisions,
temporarily missing projections, and preservation of the tour under test.
Android's shared startup observation uses the same indexed read-only provider
as its bootstrap, not the legacy accessibility-tree tag: a modal intentionally
hides covered controls, but must not hide operational state from observers.

For elements registered by Android's indexed-control modifiers, presence and
absence both belong to that index. Use `readElement(id)` in shared journeys
(or `queryAndroidExactProjection(...)` in native bootstrap). Callers cannot
select an observation backend. In particular, never use a
full-tree fallback to prove a modal has closed or was never mounted. This
stalled first-use/tour checks on hosted runners even though the app had already
completed the transition. The first-use tests execute the actual lookup and
request encoder with tree access forbidden, including never-mounted and
disposed panels. Transport unavailability is not evidence of absence: optional
presence probes must use the bounded observation contract too, without
replaying a successful action or extending the transition deadline.

Page markers have the same ownership rule. The September 24 scheduled run
failed before clicking KSEA's CSUP button: `readPage` used the positioned page
index, but `readElement("page:plate")` entered the accessibility queue while
checking that the destination was absent. Both APIs now use `readPageRoot`.
The indexed-observation tests exercise all page roots before mounting, while
visible/hidden, after disposal and during provider failures, plus the actual
transition precondition and single-click sequence. A missing destination is
normal before navigation, not permission to fall back to a tree traversal.

Settings reveals follow that rule before, during, and after lazy-list traversal.
A busy initial read must establish presence or absence before scrolling; it is
not permission to guess that the target is offscreen. The indexed-observation
contracts exercise the actual reveal method and forbid the accessibility queue,
including when the first read is unavailable.

Every control in a provider-only family must actually register with that provider.
The September 18.1 package-maintenance failure exposed Settings sliders (and help
buttons) that still used bare Compose test tags: the slider was visible in the
failure screenshot but absent from the index. They now use the shared indexed
modifier. `SettingsPageTest` physically drags the production slider and, with
`AEROBAG_E2E_ENABLED=1`, checks its bounds, value-identity replacement and disposal.
The cheap harness suite rejects bare Settings test tags so those readers cannot
silently lose a newly added control.

The November 9 run of `961c25c6` (`42720560106`) exposed a different
package-maintenance race: the journey called a catalog refresh complete when the
fixture saw its HTTP request. The old enabled Apply Changes frame was still
published; its physical tap ended at 19:53:42.559 device time, before
`LibraryRefreshSucceeded` at 19:53:42.649. No `SyncRequested` followed.
Refresh completion now requires the newly applied catalog's core-owned
`library_fetched_at_epoch_ms`, published with the rendered panel, plus idle
platform operation state and an enabled Apply Changes control. It does not need
to catch a transient refreshing frame. Failed refreshes retain the old timestamp.
Apply Changes also stays disabled during platform cleanup, matching its handler.
`offline-catalog.test.mjs` holds completion behind the stale enabled frame using
the real transition runner; the old helper fails it. The core test covers
pending/failed/successful refresh and source identity. `OfflinePackagesReadinessTest`
uses the production panel, held window drawing, physical taps, and unmount/remount;
restoring the old enablement makes its cleanup assertion fail. Artifact-request
probes retain typed request counts instead of turning every mismatch into null.

The local reproduction also exposed an independent fixture-clock dependency:
Android's default Google HTTPS connectivity probe rejected its certificate at
the historical fixture date. Sync was correctly submitted but remained queued
on an unvalidated network. Release-fixture journeys now temporarily point the
emulator's HTTP/HTTPS-slot/fallback probes at the fixture's local HTTP 204 endpoint.
This changes only test OS probe URLs, not app TLS or download constraints.
The harness waits for old networks to disappear and the replacement default
network to validate, and restores probe settings and radio enablement afterward,
including setup failure. Physical devices and non-loopback fixture URLs are
rejected. `android-fixture-network.test.mjs` covers old validation, wrong default
network, failure diagnostics and restoration; `fixture-isolation.test.mjs` checks
the actual empty 204 response.

The companion offline cold-start run exposed an older contradictory wait: after
deliberately persisting the Offline Packages page, it rejected that page as
startup-not-ready. It now uses the same painted interactive-runtime contract as
reload, preserving the disclaimer check, before navigating to and verifying the
offline chart raster and plate image. The retained-page predicate and journey
wiring are covered by the cheap harness tests.

The October 13 scheduled run of `3db6e3f` failed package-maintenance after the
same commit passed release qualification: its dim-timeout swipe landed on 30s,
not 10s. The command took 155ms; the remaining time was spent waiting for the
wrong postcondition. A controlled Compose reproduction shows the same result
when the final MOVE stops short and only UP reaches the endpoint; an explicit
endpoint MOVE succeeds across a core-state refresh. The hosted trace did not
record MOVEs, so this reproduces a failure mechanism, not proof of that event
sequence on the runner.

Exact Settings choices now use the existing publisher-validated physical
progress tap. The Material slider's track publishes its own bounds/range,
excluding the thumb insets; the driver never sets app state directly. Component
tests select every stop, including endpoints, across label refreshes and remount,
and retain sparse-drag coverage. `settings-slider.test.mjs` runs the actual
transition runner and rejects lost input, wrong stops, disappearance and rejected
delivery without retries. Completion reads the entire row's rendered state so
timeouts retain the wrong value, rather than a string of null observations.

The same rule applies to fixed state projections: `readScalarProjection`
always uses the publisher, including the first read and reads after disposal.
Do not "seed" an accessibility path first. The September 15.3 release failed
before live-feed assertions and before the airport-info swipe because layer
state and modal readiness still entered that queue. Map-layer probes now read
one indexed snapshot of core-exported options; airport scroll readiness uses
the modal's positioned indexed bounds, not its changing descendant text.
`android-indexed-observations.test.mjs` executes the real readers and HTTP
encoder with all tree access forbidden and transport failures preserved.
Map gesture obstacle collection also uses a provider-only batch query. The
batch must still include the map surface with matching bounds before choosing
a point outside the rendered controls; never interpret a missing/stale surface
as an unobscured map. Protocol 30 makes older driver APKs fail explicitly
instead of silently ignoring this query's provider-only requirement.

The September 15.4 hosted run exposed another instance in service notifications:
proving the status popup was closed still searched the tree. Status popup
presence/absence now uses its positioned indexed control, and service
collections use `readProjection(prefix)` so folded history
is an authoritative empty collection. The service-journey model rejects any
non-indexed Android observation, in addition to the actual-reader no-tree tests.

App-owned state projections intentionally remain readable behind modals and
external activities. They cannot prove that Android returned from a browser.
External-navigation journeys must observe the OS's resumed activity and a
reachable app control after Back. A URL anywhere in task history is not an
active browser: old VIEW intents survive navigation. Cheap activity/journey
models retain that history and readable background state, and reject a lost
Back action instead of accepting the unchanged startup projection.

Closing an airway picker plus a newer session revision is not evidence that
the flight-plan list has rendered the inserted airway. Wait for the selected
exit in the projected plan AND the inserted header's rendered geometry before
trying to reveal it. Model labels alone can precede list layout. Otherwise the
scroll reader can correctly report the old short list's boundary just before its
new content arrives. The controlled insertion tests separate picker closure,
session revision, plan projection and positioned rows, and forbid premature
traversal on both platforms.

Likewise, absence of the GNSS routing control during map reentry does not mean
VOR mode is selected. Observe an explicitly selected mode before choosing the
other one. The Find Route model can delay both controls without delaying the
page root, so page navigation cannot accidentally serve as mode readiness.

Restoring user choices must advance live dependency revisions; only an
unpublished transaction rollback may rewind them. Tour restoration once reused
the situation revision from its welcome step, so Close restored core's CTR state
but omitted that state from the platform update. It appeared later on an
unrelated ownship tick. Fixture-free tests now cover both the controller's
revision and the actual Start/Close mutation envelope with no intervening tick.
Do not hide that class of missing invalidation by normalizing a journey's toggle
state or adding delays before the next action.

Observation transport timeouts include both curl's exit 28 and Node's
`spawnSync` watchdog `ETIMEDOUT`. Classify both as unavailable observations,
never absent controls, and let the existing outer deadline decide whether
recovery was timely. A watchdog timeout on an action is still terminal: it may
already have reached the app and must not be replayed. Missing executables and
other permanent transport errors must not enter the observation retry path.

Android observation ownership is centralized in
`tools/e2e/android-observation-contract.mjs`. Shared indexed modifiers own app
controls, page roots, and scalar projections, including never-mounted and
disposed states. There are no legacy accessibility-only app targets. Journey
readers reject backend-selection flags. Exact reads, collection scans and
reveal helpers all query the same publisher. The empty-prefix request is the
deliberate whole-index snapshot used for map gesture geometry.

The observation tests run the real HTTP encoders and semantic readers with
controlled device I/O: absent, mounted, changed, hidden, disposed, temporarily
busy, and permanently unavailable. They forbid accessibility requests for
app targets. This catches backend drift without requiring a slow emulator to
happen to stall. It does not replace focused physical-input journeys.

Slider mutations need actionable readiness, not merely a visible element. In
the [October 24 run](https://github.com/aerobag/aerobag/actions/runs/40097894708),
`shared.receiver-replay` dismissed the layers tray and attempted a timeline seek
while the rendered slider still reported `window-focus:false`. The native
driver correctly rejected the input. Replay and Settings slider transitions now
use the existing `readAction` focus/reachability check; `readElement` remains a
read-only observation that can inspect disabled or unfocused controls. Controlled
tests run the real transition and Android reader with focus held away, then
restored with a new rendered revision. They require exactly one action after
readiness, no input for absent/disabled/unfocused controls, and terminal failure
for rejected input or an absent/wrong result. No sleep, input retry, or longer
deadline is part of the fix.

Protocol 32 requires rebuilt driver APKs. Compose publishes a window's rendered
frame atomically after content drawing, with clipped bounds, state, focus, revision and
process incarnation. Never-mounted/disposed targets give successful empty
cursors; unavailable providers fail, and duplicate live owners are errors.
The reader cannot repair an ambiguous identity by choosing the latest writer.
`RenderedObservationTest` exercises the real modifiers, physical tap/swipe,
replacement, unmount/remount, clipped geometry and retained frame snapshots.
JVM CI enables this publisher so these tests cannot silently skip it.

The October 27 scheduled run on `361f023` had a separate Android failure in
`shared.service-notifications`: a physical tap at the status badge's published
center `(720, 341)` opened the map's SPOT inspector. Both enabled and window
focus were true. A controlled reproduction with the retained APK and slowed OS
activity transitions produced the same badge-to-SPOT failure: WindowManager
was sliding the whole activity surface independently of Compose's final screen
coordinates. Drawing and focus alone do not establish that an OS-transformed
window is at those coordinates.

Emulator startup now runs `configure_emulator_input.sh`, setting and verifying
`window_animation_scale` and `transition_animation_scale` to zero before declaring
readiness. It does not change `animator_duration_scale`, Compose animations,
production APKs or physical tablets. Failed writes/reads or ignored settings are
fatal setup errors. Shell-boundary tests exercise those cases and idempotence;
a Compose physical-touch test covers the real badge inside the map gesture owner,
including replacement of its warnings while pressed. That component test passed
before the setup fix, ruling out the simple map/badge routing hypothesis.

With the same APK and one physical tap, the controlled failure became a successful
panel opening (339 ms response). The unchanged Android notification journey also
passed (272 ms to open the status panel), as did the 11 focused badge/map input
tests. No input retry, sleep or extended action deadline was added. Diagnostic
artifacts are under `/tmp/aerobag-badge-20261027`, including `red` and `green`.
This is focused verification, not a new full hosted qualification.

Android pre-draw is not Compose's completed-layout boundary: Compose can perform
internal measurement in `dispatchDraw`. The September 25 `63c995ac` hosted run
exposed this in three independent lanes: the expanded Debug Diagnostics header
was published alongside the collapsed list's end-of-scroll boundary. Traversal
then searched upward and missed the new controls. A non-painting view overlay
publishes after the rendering window's content, including its late measurement;
no per-journey wait or action retry repairs mixed-frame observations. The
controlled expansion test holds drawing after composition/pre-draw and requires
the last rendered frame to remain authoritative. Tests also exercise real list
expansion, physical scrolling, disposal/remount, and state-only frame scheduling.

An indexed geometry read must not contact the app through the IME. The September
25 hosted map-readiness failures exposed an unconditional `getExtractedText`
probe per result, including every entry in a whole-map query. That reintroduced
main-thread IPC behind the supposedly independent publisher and multiplied its
cost by the number of controls. Only an exact read of an enabled, focused text
editor in the focused window may inspect its input connection; collections
report geometry/state without probing editor readiness. Robolectric compiles
the actual driver sources and exercises these boundaries with a controlled IME,
including a focused editor in the collection and an unready exact editor.

Procedure transition controls identify both the enroute and runway transition;
several runway choices can share one enroute transition. The strict publisher
exposed six simultaneous `ARRIE` owners that the old last-writer-wins index hid.
Physical-touch component tests select each distinct choice, and shared journeys
match the transition identity rather than guessing from substrings in labels.

Background surface focus must not override a user's intervening editor focus.
The September 25 airport-info journey delivered its Search tap, but the map's
deferred keyboard-focus effect took focus back on the following frame. Map and
plate surfaces now share `surfaceKeyboardFocus`, which checks descendant focus
at the time it acts. `SurfaceKeyboardFocusTest` physically taps the production
Search field between frames, including while a menu closes and after remount;
the old unconditional request fails these cases. Text-focus observations retain the unfocused control
in failure diagnostics instead of reducing every mismatch to null.

The same run exposed product acquisition blocking Android's SSE reader. A catalog
could require a long NOTAM delta chain; awaiting that chain before reading the
next event delayed service bulletins and heartbeats too. Acquisition has one
coalescing worker; stream delivery, policy changes and retry timers only wake it.
Core still owns resource selection, retry policy and installation decisions.
`AndroidLiveFeedClientTest` uses the real HTTP/SSE client with a held product
response and fifty subsequent catalog events. It requires bulletin delivery
before releasing the response, then checks that only one pending acquisition
pass remains. No sleeps, deadline inflation or action retries establish readiness.

Modal presence is rendered presence on both platforms, not a core-model request
to open a detail view. Android's former `readModal` shortcut could finish before
any facts rendered and report a closed dialog before its input surface vanished.
The shared reader now uses the positioned modal index. Controlled tests hold
open/close intent ahead of rendering, including retained state during remount.
The airport-time journey also waits for a rendered value and requires its timezone
basis to change; a minute tick or first paint cannot satisfy a toggle. Its tests
delay the first label, advance the clock around the click, and drop the toggle.

A reopened tour lesson is not ready just because its saved title appears. Its
scene still has to mount and place the callout around the target. Every tour-step
transition now waits for both the requested title and the existing enabled Next
control, which the rendering owner disables during preparation. The controlled
test covers initial and retained-step entry with delayed geometry. Do not click
Start over at the temporary pre-scene panel position or add settling sleeps.

Traversal gestures drag less than one viewport and hold before lifting to avoid
a fling skipping unobserved rows. An airway picker trace showed eleven rows of
movement in an eight-row viewport, missing YKM in both directions. This is an
input gesture shape, not a post-input sleep: completion still requires the
published scroll position to change and motion to end. Preserve the raw last
observation on timeout and log each traversed position.

Indexed containers do not synthesize descendant text by walking accessibility.
When a journey checks displayed content, its rendering owner must publish that
content with the shared label/control modifier. Airport facts, NOTAM/TFR
readers and startup errors have component tests for this contract, including
replacement and disposal. Publishing an ID alone only proves geometry/presence.

Scroll widgets publish position, direction availability and motion state. A
physical gesture completes only when that owner moves and stops; reaching an
edge is determined by its published direction flag. A stall, disappearing
owner or broken provider fails rather than being mistaken for an edge. Live
ETA/clock changes are irrelevant. Controlled tests keep clocks ticking on every
read and assert one gesture even when a transient observation fails.

Native smoke's package-only server still needs the Rust bulletin validator.
Its launcher builds that dependency in the checkout-owned shared Cargo target
before starting the bounded HTTP readiness wait. Retain build/startup logs and
fail immediately when the child exits. `run_e2e_ci.sh --check-package-server`
exercises this exact entrypoint without installing an image or touching an
emulator. Python bulletin tests run it with fresh data roots and a tiny local
publication, validate the resulting bulletin with the real Rust binary, and
exercise early process failure. A warm build cache must not imply a populated
artifact-local `target/debug` directory.

Cheap preflight, fast/full release preflight, and the hosted harness job all use
`ui/web-app/scripts/run-target-workspace.sh inner:test:harness`. This prepares
lockfile-controlled dependencies and exports their workspace before selecting
every `tools/e2e/*.test.mjs`. The harness owns a separate workspace from the
parallel web checks; it must not depend on their setup or source-tree
`node_modules`. A cold, offline bootstrap regression uses a tiny local package
and runs the real entrypoint with the workspace environment unset.

Android JVM tests include small Compose/Robolectric component tests, with a
pinned Android SDK level and no production data or native-core initialization.
Use physical `performTouchInput` for input routing and layering: semantic
`performClick` bypasses hit testing and can make an untappable control look
functional. `MapSurfaceLayersTest` includes a reproduction of a non-consuming
full-screen editor intercepting HOME, plus portrait/landscape tests of the
production layer container and uncovered map input. This belongs in ordinary
CI and cheap preflight, not in another release-only gate.

Android map-follow gesture completion must read current layout dimensions and
follow state. A retained local function reference once captured the initial
zero-size map, skipped offset synchronization, and snapped ownship back to the
center on the next update. `rememberMapFollowViewportSync` uses Compose's
`rememberUpdatedState`; its physical-input component test retains the callback
from before layout and changes the command sink while a pointer is down. E2E
builds retain viewport handoff logs. Native failures retain the result assembled
before the error, and temporal assertions retain bounded, copied observations
so a lost offset can be distinguished from missing or unavailable evidence.

Web session mutations must use the adapter's injected clock. The main page and
worker have separate globals: raw worker `Date.now()` in map inspection once
advanced core beyond every fixture-clock ownship sample, leaving Bad AP stale
forever. The adapter regression puts wall time an hour ahead and advances the
session clock explicitly; waiting longer cannot fix that defect.

For navigation effects, exercise real removal from and reentry into composition,
not just rerendering an always-mounted helper. `AirwayRoutingNavigationEffectTest`
distinguishes a newly activated editor from mounting an existing draft; persistent
state must not replay a one-shot navigation request. These component tests use
Compose's controlled synchronization, without sleeps, emulator startup, or FAA
fixtures. Their pinned test-library/SDK dependencies still require cold setup.

Map inspector item tests mount the production `MapSelectionTray`, including its
horizontal scroll and NOTAM wrapper. September 18.1's TFR journey found an actual
zero-width item: a weighted child inside an unbounded scrolling row collapsed.
`NotamBadgedControl` reserves badge space with weight only when width is bounded.
Physical component tests cover badged and unbadged items, separate item/badge
actions and an offscreen item; the existing flight-plan badge tests cover its
bounded and overlay layouts. Waiting longer cannot make a zero-width button
reachable.

For overlapping async UI actions, control completion order instead of repeating
a journey until a race appears. `cloudActionFeedback.test.tsx` mounts the actual
React Cloud page in a per-file jsdom environment, clicks its DOM buttons, and
uses manually resolved/rejected promises at its action boundary. Resolve the
newer action, flush React with `act`, assert its rendered feedback, then finish
the older action and assert that feedback remains. Cover stale successes and
errors, normal ordering, and legitimate latest-action errors. No sleep, timer
advance, polling, cloud server, native core, or browser startup is involved.
These tests belong to the existing web unit suite and therefore cheap preflight
and ordinary CI. They test feedback ownership, not actual clipboard permissions
or browser hit testing; keep representative real-platform journeys for those.

`mapSelectionRequests.test.ts` controls worker completion across automatic
viewport movement, newer point/search requests, explicit cancellation, and late
success/error feedback. The web controller distinguishes frame-bound point hit
tests from named search intent: ownship-follow may invalidate the former, never
silently the latter. Search resolution, selection and feedback share one owner;
manual gestures, edited/dismissed search, mode/session/page changes and unmount
cancel it. Keep the App wiring checks as well as these executable owner tests.

Plate journey helpers must prove the requested document's rendered viewport,
not merely its selected launcher label. That label can exist in folder mode or
arrive during navigation. The foundation tests exercise all three selection
paths (already selected, selected during navigation, newly selected) on both
platforms, with delayed presentation and a stale other-chart viewport. Missing
folder controls/tiles are not positive evidence that the viewer is ready;
conversely, web can prepare the correct viewport behind an open folder. Require
both the grid closing and the requested viewport, including after a tile click.

Selection itself also has an interaction contract. On October 4, 2026, scheduled
run `37210651272` failed `shared.plate-advisories-and-references` on Android s3
after six successful daily runs on the identical commit. Navigation was still
selecting the TAC collection when the helper opened its chart picker. The helper
read the old launcher title, but input readiness then observed the requested
Seattle TAC already selected. The transition correctly rejected a postcondition
that was true before its click; the picker remained open. This was not a resource
timeout or evidence that the app was unresponsive.

The conceptual error was treating a selected value as proof of a completed
interaction. Rechecking the value before calling `runtime.action` only narrows
the race; it cannot remove it. `selectClosingTrayOption` now owns the completion
contract for plate/airport and aircraft/profile pickers: deliver one choice click,
require the menu to close, and require the chosen value (not just any changed
label). Selection can precede or follow the click. Do not weaken the transition's
preexisting-completion check or replace selection with a Back action. Toggle menus
that intentionally remain open have a different contract and do not use this
helper.

`tray-selection.test.mjs` drives the real journey runtime and transition runner
with controlled driver observations. The original implementation failed all four
platform/plate-picker variants when selection arrived during input readiness,
with the exact hosted precondition failure. Coverage also separates label updates
from menu closure, checks selected/open pickers, and rejects lost clicks, menus
left open, and wrong selections sharing a label prefix. Logical observation time
makes negative cases immediate, without changing production deadlines. Earlier
helper tests stubbed `runtime.action` by applying the result first; those tests
could never exercise the failing precondition. Keep cheap owner tests on the
production transition path as well as real-platform journeys.

Readiness must belong to the resource actually rendered. A selected chart ID
plus a retained viewport once authorized wheel input before the new image loaded;
the handler correctly ignored it, and no amount of completion polling could
recover that one-shot gesture. Web publishes the plate viewport only with the
selected image's dimensions and commits handler geometry in a layout effect.
Android publishes it only with a decoded bitmap and display geometry.
`produceKeyedResourceState` keys the Compose state as well as the loading job:
ordinary `produceState(keys)` briefly retains the previous resource's value.
Use that owner for replaceable asynchronous resources. React image load events
and Compose's controlled effect dispatcher exercise these boundaries cheaply.

Use `gesturePlate` for plate gestures. It records typed before/after geometry,
requires the same document, and checks zoom or pan in the requested direction.
Repeated identical samples are not a substitute for loaded-resource readiness.
Browser gestures validate retained bounds and hit-test the target, subscribe
before sending native CDP input, and await delivery of the final browser event.
A CDP acknowledgement alone does not prove delivery. Delivery still does not
prove application behavior: the semantic postcondition remains mandatory.
No action is retried. The structural audit includes gesture helpers and rejects
mutations inside observation predicates as well as observation readers.

Prefer `runtime.observe(description, read, accept)` and a transition's separate
`completionSatisfied` predicate to comparisons that discard every nonmatching
state as `null`. Failures retain the last value and a bounded history of changed
observations. A wrong document, wrong direction, or unchanged zoom should be
visible in the failure artifact.

Do not make hit-test expectations depend on arbitrary map geography. The
inspector journey chooses an unobscured point and explicitly selects SPOT if a
nearby feature wins. The core hit-test regression uses both an empty feature
set and colocated airports to prove automatic SPOT fallback and airport priority;
the platform journey proves that SPOT is reachable and its terrain result lands.
The old `inspector.spot-fallback` E2E check is therefore named
`inspector.spot-selection`, matching what the real-platform test establishes.

Raster request tests cover both slow success and stalled-request recovery.
`RasterTileImage.test.tsx` controls DOM load/error events and the recovery clock:
elapsed time must not cancel pending images, either request can win, and a tile
fails only after both attempts report errors. The p0 `web.raster-slow-loads`
journey uses a fresh browser context and delays real fixture tile responses by
4.5 seconds, then requires every planned tile to render. This reproduced the
L41 blank-chart bug before the fix; fast local tile loads and the older
`web.raster-load-recovery` stall test did not cover slow successful transfers.

Harness model tests establish that a journey rejects modeled defects; they do
not establish that platform navigation or rendering works. New or changed
journeys require a focused real run on every claimed platform, with matching
application bytes. Preserve that evidence and explicitly report unrun checks.

Python preflight also verifies producer telemetry contracts. Hosted Python CI
fetches history/tags and compares immutable definitions and monitoring coverage
against the push/PR base SHA, not just the current tree. Both paths compare
against production and the checked-in coverage baseline. See
[telemetry contracts](../../contracts/telemetry/README.md) before adding a
measurement or intentionally removing coverage.

## Hermetic Inputs

All hosted workflows pin `runs-on: ubuntu-24.04`, including release journeys,
fixture tests and diagnostics. Do not use `ubuntu-latest`: release
`2026-10-23.1` ran Python CI on Ubuntu 26.04 after the preceding successful run
used 24.04, exposing two old test assumptions. The dateline geometry test required
bit-identical floating-point results, and the Cargo GC test assumed tiny files
and their directories always exceeded 16 KiB of allocated space.

Geometry now checks an absolute 1e-8-pixel tolerance with no relative tolerance;
the independent longitude-branch assertion remains. GC fixtures allocate real
dependency data, measure usage with production's `du` accounting, and exercise
limits one byte below, exactly at, and one byte above that usage while checking
that runnable binaries survive unchanged. These fixes do not depend on the OS
pin: cleanup also passes on tmpfs, and the geometry assertion accepts the hosted
fused-arithmetic residuals while rejecting an actual subpixel displacement.

`runner-image-workflow.test.mjs` checks every execution job's OS pin in cheap
preflight and ordinary CI. An OS upgrade must update the workflows and that
policy deliberately, review dependency changes, and pass ordinary CI, fixture
CI and complete release journeys before accepting the new baseline. This pins
the OS release, not an immutable VM snapshot: security/runner-image updates
continue, so tests must still tolerate valid numeric and filesystem differences.

Every `android-actions/setup-android` step must specify `packages` explicitly,
including `platform-tools` but never the obsolete `tools` package. The pinned
action already installs modern command-line tools, yet defaults to requesting
`tools platform-tools`. On 2026-09-14 that unchanged default succeeded at 15:56
UTC and failed at 20:29 with "Failed to find package 'tools'", blocking E2E
before the app build. Ordinary CI's explicit package list was unaffected.
Keep each job's platform, build-tools, NDK and emulator requirements explicit
in its dependency step. `android-sdk-workflow.test.mjs` parses all workflows
and guards this policy in cheap preflight and hosted harness tests; it failed
at all five E2E setup sites before the fix. The YAML parser is a pinned test-only
dependency, not part of the shipped web app.

Fixture-free jobs must make the absence of production data explicit. Core tests
set `AEROBAG_ARTIFACT_READ_PATH` to an empty runner-owned directory. A local
`/root/aerobag-artifacts` tree once allowed an overbroad ignored-test selection
to pass, so an unset artifact path is not evidence that a test is fixture-free.

Web jobs must also be independent of source-tree `node_modules`. Test and build
dependencies belong in `ui/web-app/package.json` and are installed by CI. The
target-workspace entrypoint is:

```sh
./ui/web-app/scripts/run-target-workspace.sh
```

Some scripts are symlinked into that workspace. Module lookup must start from
`process.cwd()` rather than `import.meta.url`, because the latter resolves the
symlink back into the source tree and can silently consume a developer's
`ui/web-app/node_modules`.

System packages are dependencies too. Declare them in the narrowest job that
uses them. For example, only the plate screenshot journey installs
`python3-pil` in ordinary E2E; the heavy NEXRAD replay also declares it because
the source-grid tiler imports Pillow.

Service sandbox configuration needs real service-boundary tests. Archive Python
and Borg tests passed outside systemd, but the deployed unit made all temporary
paths read-only and placed hardlink source/destination across separate mounts.
`test_archive_sandbox.py` boots the generated units with tiny private fixtures,
checks filesystem restrictions and hardlinks, and commits/restores both Borg
repositories. Python CI runs this narrow suite explicitly with sudo and
`AEROBAG_REQUIRE_ARCHIVE_SANDBOX_TEST=1`: missing prerequisites fail that step,
not silently skip it. Ordinary non-root discovery reports these cases as skipped;
root local preflight runs them when Borg and systemd are present. Test services,
mounts, and data have unique names and are cleaned up without production access.

The named `Live-feed controller proxy cutover` CI job installs nginx and pytest
and explicitly runs `tools/ci/live_feed_proxy_smoke.py`. It exercises real
controller activation, generated routing, direct provider revalidation, nginx
reload/rollback and SSE/HTTP cutover against independent synthetic daemons.
It uses only loopback listeners and private PID/config/log/temp paths, never
host systemd. Set `AEROBAG_TEST_NGINX` to an extracted executable, or install
`nginx` on PATH for local release preflight and full qualification. Their
`ci-live-feed-proxy` lane requires it; cheap preflight excludes that lane and
generic Python discovery does not select the smoke script. Failure evidence is
retained under `AEROBAG_PROXY_SMOKE_ARTIFACT_DIR` (a fresh temporary directory by
default) and uploaded with individual JUnit results by the hosted job.

Cheap preflight uses the checkout's `ui-target/shared/rust-target` by default,
or an explicit `CARGO_TARGET_DIR`. Do not share Cargo's executable output
directory between concurrent checkouts: a fresh fingerprint can otherwise run
the other checkout's most recently linked generator binary.

## Fixture Ownership

`test-artifacts.lock.json` is the authority for the artifact repository commit,
fixture path, and fixture contract version. Fetch fixtures with:

```sh
python3 tools/ci/fetch_test_artifacts.py \
  --fixture <fixture-name> \
  --destination "$AEROBAG_TEST_ARTIFACTS_ROOT"
```

The helper performs a sparse fetch of only the selected fixture subtree. Do not
replace the compact Android publication with the approximately 19 GiB
production publication.

Heavy fixture replays run for changes under `product/preprocessor/**`,
`crates/**`, or `test-artifacts.lock.json`, as well as changes to their workflow
and fixture-fetch/report helpers. They also run every Monday at 09:23 UTC and
through manual dispatch. Keep this path-filtered workflow non-required; GitHub
leaves a required workflow pending when path filters skip it.

NOTAM admission/identity/effects/expiry changes also need the full NMS replay and
a reviewed fixture-expectation update; a green cheap preflight cannot establish
that the external golden remains current. The fixture-free `projection_test`
cases cover real collector-to-client transitions for airport AIRSPACE, NAV,
OBST, and SVC, including expiry, duplicates, cancellation, and server-only
facilities. See the [September 11 audit](notam-projection-audit-2026-09-11.md)
for the missed expectation update that left Heavy Fixture CI red.

A narrowly scoped fixture job must select its exact test or test family.
`--run-ignored ignored-only` is not sufficient: it selects every ignored test
that survives the other filters. For example, the METAR fixture job adds:

```sh
-E 'test(/generic_metar_delta_fixture_reconstructs_three_hour_capture$/)'
```

When a fixture's structure changes, update its contract version and the lock
manifest. Do not weaken the consumer with field-level fallbacks.

NAVDB rollover no longer fetches two historical FAA cycles. The permanent
[logical source](../../crates/nav-db-fixture/README.md) lives in this repo and
generates initial, changed, and rejected NAVDBs through the production encoder.
Its Rust regression is an ordinary, non-ignored test in application-core CI;
there is no duplicate fixture job. Shared-crate CI tests the generator and
preprocessor CI tests its publication windows. The web lab uses the same generator. No FAA
calendar turnover or external fixture-repository publication is involved.

When the production NAVDB contract changes, review/migrate that source descriptor
and records. Regenerate the independent smoke and release-journey fixtures from
one available publication, and publish those together:

```sh
python3 tools/ci/build_e2e_package_fixture.py \
  --source-publication /path/to/published \
  --output /path/to/test-artifacts/e2e/android-smoke-publication \
  --cycle <available-cycle>
python3 tools/ci/build_release_journey_fixture.py \
  --source-publication /path/to/published \
  --output /path/to/test-artifacts/e2e/release-journey-publication \
  --primary-cycle <available-cycle> --had-query /path/to/had_query \
  --live-feed-source /path/to/pinned/live-feeds/fresh
python3 tools/ci/verify_fixture_contracts.py \
  --fixture-root /path/to/test-artifacts \
  --fixture android-smoke-publication \
  --fixture release-journey-publication
```

Commit and push the artifact repository first, then update its commit in
`test-artifacts.lock.json`. Fixture-backed jobs run the same contract check
immediately after sparse checkout, before expensive setup.

## Nextest Results

`CARGO_TARGET_DIR` controls compiled outputs, but nextest's configured JUnit
path remains relative to the Cargo workspace. The current reports are:

```text
crates/target/nextest/ci/junit.xml
ui/core-rust/target/nextest/ci/junit.xml
product/preprocessor/target/nextest/ci/junit.xml
```

Keep workflow summary and artifact-upload paths pointed there unless the
nextest configuration itself changes.

## Android Emulator

`avdmanager list avd` is authoritative for an AVD's path. Do not assume
`$HOME/.android/avd`; GitHub-hosted Android tooling may create it elsewhere.
After discovering the path, export its parent as `ANDROID_AVD_HOME` before
starting the emulator. Otherwise the emulator can reject an AVD that
`avdmanager` just created because it searches a different legacy directory.

`ui/android-app/scripts/start_emulator_stack.sh` owns this behavior. It also
enables the hardware keyboard in the discovered `config.ini`.

Every external readiness wait must:

- have a finite deadline;
- check whether the process being awaited has already exited;
- print the relevant log tail or state on failure.

Do not add an unbounded `adb wait-for-device`. It once hid an emulator startup
failure for roughly 20 minutes. The stack script now bounds adb discovery,
checks the emulator PID, and prints `emulator.log`.

Chrome's `chrome_devtools_remote` socket is a readiness condition, not an
application assertion. A cold hosted runner needed more than 15 seconds to
create it, so the deadline is 60 seconds. Increasing that readiness budget did
not weaken the journey's requirement that the socket appear or its live-feed
recovery assertions.

Desktop Chrome journeys use the DevTools pipe transport. Unlike the ephemeral
listener, it cannot lose a port race or fail while announcing a websocket URL
late in a long Android shard. Readiness is still proved by a bounded
`Browser.getVersion` CDP request. The pipe client also watches Chrome's process
exit, so inherited pipe descriptors cannot hide an early browser exit until
the readiness deadline.

Qualification installs the version/SHA256 in `tools/ci/test-browser.lock.json`
using `tools/ci/install_test_browser.py --destination DIR`. This sets `CHROME_BIN`
through `GITHUB_ENV` on hosted jobs; optional local qualification sets the same
binary explicitly. Never fall back to ambient Chrome on installation failure.
The cheap preflight does not install or launch a browser. Downloaded browser
files also avoid the captured cold runner-image I/O bottleneck; evidence and
limits of that diagnosis are in the [hardening work log](ci-hardening-plan.md).

`Chrome startup diagnostic` is a small non-qualifying workflow, separate from
release journeys. Its default tests the pinned browser; manual
`compare_system=true` compares cold/preloaded system Chrome as well. It retains
every first failure and executes real reset/reload boundary checks without an
app build. It cannot issue or satisfy release qualification receipts.

Release Android jobs install a same-signed instrumentation APK that serves the
rendered observations over an adb-forwarded localhost port. Do not replace
rendered-node actions with direct app/core hooks. A visible, enabled control
has its published identity and bounds revalidated before a physical gesture;
the journey must still observe the specific semantic result. Text uses the
test IME and verifies the rendered value. Sliders publish their pointer range
for a validated physical tap. Accessibility trees remain available for failure
diagnostics, not ordinary app readiness or absence checks.

## Timing Rules

Start relative test clocks after expensive setup. The NAVDB rollover journey
once computed its transition timestamp before generating its publication.
Generation took longer than the 45-second delay on GitHub, so the browser never
saw the expected initial cycle. The publication generator now resolves a
relative delay from the current time only after package materialization.

Hosted Chrome-on-Android consumes a verified immutable web bundle; it does not
compile or start Vite. In local source-build mode, it prepares generated web
sources and WASM before starting Vite's readiness deadline. Cold compilation has
its own bounded build budget; the server phase runs only `inner:serve:dev`, with
no generation or compilation. Do not put `inner:dev:fast` back inside the
server-readiness wait. Supplying `--web-url` uses an existing server and skips
local preparation.

Keep this distinction explicit:

- readiness deadlines absorb legitimate runner variability;
- behavioral deadlines and assertions define the product contract.

External HTTP timeout tests must distinguish transfer termination from host
throughput. `preprocessor-fetch` tests assert curl's typed timeout exit status
against a loopback endpoint that never responds, plus connection and partial-file
cleanup. They separately check the exact configured deadline arguments. Do not
add an elapsed-time assertion around subprocess startup, cache access and cleanup:
that once failed under concurrent preflight load despite curl returning a timeout.
Each cache/authentication combination has its own test and diagnostics. A separate
test watchdog closes the endpoint on a hang and always fails the case; it is not
an alternate successful timeout. Endpoint workers are joined even on early exits.
Use controlled watchdog events to test teardown, not sleeps or retries. Actual
latency requirements belong in resource-controlled workload tests.

The daemon's loopback response tests use a shared HTTP exchange lifecycle. The
connected pair is established before handler execution, worker progress identifies
request/response phases, and a supervisor owns the hang watchdog. All error and
panic paths close both sockets and join both workers, retaining the originating
failure plus both outcomes. A client socket's five-second read timeout previously
returned early and detached a server that then panicked with Broken Pipe. That
was neither a useful latency measurement nor correct test teardown. Controlled
tests inject client failure, server panic and watchdog expiry while I/O is pending;
no sleeps are used to establish progress. Production request/SSE deadlines are
unchanged; functional response assertions still check the actual served bytes.

The production-worker isolation test also asserts ordering, not host disk speed.
It holds the slow builder on an explicit gate while the observer executes two
real publication ticks, consumes their already-announced SSE events, and checks
status. Only then can it release the slow builder and verify both catalog entries.
Do not wrap those fsyncs and compression subprocesses in a channel performance
deadline: concurrent release-preflight IO once made valid publication exceed ten
seconds. The nextest process watchdog bounds deadlocks separately; it cannot
release the gate or turn blocked work into a passing test. Early errors/panics
drop the gate sender before joining the worker.

Shared observations own deadlines even when a probe or event notification never
settles. Only `TransientObservationError` permits another read. A terminal
pre-action read forbids mutation; an action timeout aborts the journey, never
retries the action. The optional abort signal cannot undo already delivered
input. Failure diagnostics have a separate bound and retain the initiating error.
CDP load completion must match the requested frame/loader; old/foreign load
events and disconnected targets cannot masquerade as successful navigation.

Do not turn a product failure into a pass by adding a fallback or weakening an
assertion. First establish whether the failure is setup readiness, test timing,
or application behavior.

## Failure Signatures

| Symptom | First check |
| --- | --- |
| Fixture-free test passes only locally | Production artifact paths or other developer-owned data are still visible |
| Web E2E cannot import a package in CI | Dependency is undeclared, not installed in the target workspace, or resolved through the script's source symlink |
| More fixture tests run than the job owns | `--run-ignored` lacks an exact nextest expression |
| JUnit upload says the file is missing | Workflow points under `CARGO_TARGET_DIR` instead of the workspace-relative nextest path |
| Emulator says an AVD does not exist | Compare `avdmanager list avd` with `ANDROID_AVD_HOME` |
| Emulator job hangs without diagnostics | A readiness path still uses an unbounded wait |
| NAVDB rollover misses its initial cycle | A transition clock started before fixture generation completed |
| Plate journey fails before the app starts | Verify `python3-pil` is installed for that matrix row |
| Android Chrome fails before CDP connects | Inspect emulator diagnostics and the bounded DevTools-socket readiness wait |

Hosted failure artifacts are retained for 14 days. Inspect the uploaded journey
directory and `.ci/ui-target/android/emulator-stack-5900` before changing code.

## Repository Authentication

GitHub deploy keys are repository-specific. GitHub rejects attaching one key to
both `aerobag/aerobag` and `aerobag/test-artifacts` with "key already in use".
Use a dedicated key per repository, or use a GitHub App when one identity needs
access to multiple repositories.

The test-artifact lock uses a public HTTPS URL for reads. Write access for
publishing fixtures is a separate credential concern and must not be required
by CI test jobs.

## Release qualification and stability testing

### Dynamic controls and Android startup pressure

The October 12 release journeys exposed a real Settings mis-tap: the barometer
became available between pointer down and up, a positional grid slot changed
from AGL to target altitude, and Compose invoked the replacement callback.
Settings now projects the stable core-owned catalog (with unavailable values
blank), independently of which cells can currently appear in the live banner.
Android also keys each grid control by its row and cell identity so a replaced
control cannot inherit a held gesture. `SettingsPageTest` inserts a cell during
physical input; the core test exercises arrival, disappearance and saved
visibility preferences. Do not fix similar races with a wait for an arbitrary
number of unchanged grid samples.

The Home navigation failure eventually reached Home, after its six-second
deadline. Logs showed source-status commands blocking the UI thread behind
session/feed work; the failure stack also showed Compose processing the
accessibility tree. Background command delivery now runs native operations on
IO and publishes on the caller's dispatcher, with held-operation, failure and
cancellation tests. Outlined labels expose one accessible text value instead
of all seventeen paint copies. Navigation request/commit logs are enabled in
E2E builds to distinguish lost input from delayed rendering in future failures.

Native startup and shared Android transitions use the same single completed
render-frame evidence. The old native helper required a second successful
sample even when the first arrived within the functional deadline. Its
controlled near-deadline regression runs the real transition runner. Deadlines
and single-action delivery are unchanged; tour closure still requires both
panel absence and the Home destination, and mismatched state is retained.

The implementation/audit checklist and retained findings live in the
[CI hardening plan](ci-hardening-plan.md).

### Fast iteration without weakening qualification

Run `tools/ci/fast_release_preflight.py` on the integrated clean commit first.
Full local qualification reuses its complete, exact-commit ordinary-CI evidence
when the receipt and lane logs are available. It still runs every required
journey repetition and never carries journey passes across commits or retries.

Each attempt retains its own run directory, printed at startup. A new attempt
does not delete the previous failure, app bundle, fixture, or logs. Local full
qualification and focused diagnostics take a host-wide lock because their
emulator/fixture lanes use fixed ports. An overlapping invocation fails promptly.

For a failing journey, reuse the retained inputs through the diagnostic command:

```sh
python3 tools/ci/diagnose_release_journey.py \
  --from-run /tmp/aerobag-local-candidate-COMMIT \
  --platform android --journey shared.inspector-details --repetitions 20
python3 tools/ci/diagnose_release_journey.py \
  --from-run /tmp/aerobag-local-candidate-COMMIT \
  --platform web --journey shared.about-and-saved-state --repetitions 20 --net-log
```

This checks the bundle and fixture inputs, runs the existing lane setup and
cleanup, and records app/harness revision provenance in `diagnostic.json`.
The app is the **retained build**, not an automatic rebuild of the current tree.
Use it for harness iteration; rebuild the app after application changes.
Diagnostic results never create qualification receipts. A diagnostic pass after
a failure is not permission to retry the candidate into green.

Web journeys automatically retain `chrome-netlog.json` alongside failure
artifacts, including worker fetch evidence without attaching a worker debugger.
Failures before the journey starts also retain `runner-failure.json` with the
startup phase, Chrome process state before and after teardown, launch arguments,
and drained stderr. Inspect it when browser readiness fails before a
`result.json` can exist.
Default capture excludes sensitive payloads. Successful runs discard this log;
`--net-log` retains it during focused investigations. Use that evidence to
distinguish transport failures from application failures before changing waits.
Do not enable the DevTools Network domain merely for qualification diagnostics;
the independent netlog covers both page and worker requests. Startup navigation
is single-shot, including browser-canceled module fetches. Only read-only DOM
observations interrupted by navigation are transient, within their existing
deadline; clicks and application failures must never be retried into green.

Web test **reset** replaces the entire browser context, including its storage
and caches. Clearing origin data inside a reused context left intermittent
module-loading failures during immediate startup. Use the shared page lifecycle
helper, not a delay or a startup retry. A **reload** replaces only the page and
retains its browser context, so saved-state and offline-persistence assertions
still exercise the same storage. Permissions are scoped to that context.

### Complete workload

Scroll completion includes the platform overscroll effect, not only the content
position. Compose can consume the next tap to stop an edge-stretch animation
after `isScrollInProgress` becomes false. The observed wrappers pass the normal
platform effect explicitly and sample `isInProgress` at the frame boundary.
This requires Compose 1.8's public overscroll API (compile SDK 35; the pinned
journey emulator remains API 34). Do not replace this with sleeps, disabled
overscroll, or private Compose reflection. Physical gesture delivery callbacks
are input receipts, not substitutes for the semantic postcondition.

Rotation likewise requires both the rendered app orientation and WindowManager's
completed rotation/layout. A landscape-shaped app frame may exist before the
OS stops transforming/canceling physical input. The bounded OS observation is
separate from the app's indexed UI observations.

The normal low-latency release path is `tools/prod_manage.py --stage`: run the
cheap emulator-free ordinary-CI preflight, then start deployment and hosted
exact-release qualification concurrently. Do not insert a full local pass or a
hosted candidate round trip by default. Promotion still requires deployed
staging checks, ordinary CI, and the full exact-tag journey run to pass.

`--stage --watch` follows those checks after deployment instead of returning
immediately. Resume with `--qualification-status --watch`. It pins one release,
polls every 30 seconds, stops on failure/cancellation or full success, and has a
one-hour post-deployment budget (`--watch-timeout SECONDS` to override).
Interrupting or timing out the watch does not cancel jobs or promote anything.

`tools/prod_manage.py --prequalify` optionally runs the complete workload locally.
Ordinary CI lanes, three web priority lanes, four fresh Android shard lanes
(each spanning all priorities), and the native journeys run with the same
boundaries as the hosted matrix. The local qualifier isolates GUI-heavy phases
to avoid contention between emulators and browsers on this one host.
The local run builds one immutable app bundle, uses pinned fixtures, and runs
each release journey **once**, without trimming priorities or native checks.
It stops locally, without GitHub API credentials, a candidate-tag push, or a
hosted wait. It requires clean synchronized `main`; receipts are exact-commit,
not transferable to a different revision. The command runs fast preflight first
so those checks are cached for both the full run and a later `--stage` of the
same commit, even if a journey fails. A cached receipt is not a fresh test run.

#### Stability testing is not a release gate

Use `tools/ci/local_candidate_qualification.py --repetitions 5` for an explicit
full local stability check, or the focused diagnostic command above when
investigating one journey. Full stability receipts live separately under
`.git/aerobag-local-qualification/stability/`; they neither overwrite nor stand
in for the normal single-pass receipt. `--check --repetitions N` checks evidence
for that exact count. Every requested repetition must pass; this does not add
retry-to-green behavior.

Hosted manual runs can select `release_candidate=true` for all priorities and
`repetitions=5` (or another offered count) for repetition testing. Counts above
one use the `Journey stability` run title and cannot satisfy candidate or release
qualification. Normal release tags and optional `candidate-*` tags default to
one pass. `prod_manage.py --candidate-status` remains a read-only view of legacy
or manually requested hosted candidate runs, not local prequalification status.

#### Latency and local parallelism

September 8 measurements on the 20-core, 96-GiB dev host: fast preflight took
2m22s; the five-pass local workload took another 44m29s; its five-pass hosted
candidate took 58m04s. The subsequent
[one-pass hosted release](https://github.com/aerobag/aerobag/actions/runs/34264045527/attempts/1)
took 22m47s (excluding the later manual rerun of a failed browser startup).
Per-journey Android medians were about 2.4 times slower hosted, not
five times, and GitHub runs more lanes concurrently.

A one-pass local workload including fast checks is **estimated**, not yet
benchmarked end to end, at about 18 minutes with warm inputs/caches. With no
failures, adding it serially to a ~23-minute hosted run increases latency; use
it selectively, not as the normal release path. The measured staging deployment
itself took ~24 minutes and overlapped the hosted checks.

Ordinary CI already runs multiple lanes in parallel. Android defaults to two
concurrent emulators, each with fresh shard state. An explicit
`--android-workers 4` could theoretically save roughly three minutes on one
complete pass, but this is not a contention-tested result. No utilization trace
was retained for the earlier run, so spare hardware capacity is not proof that
more GUI concurrency is safe. Keep browser phases isolated from emulators;
benchmark a worker change before making it the default.

An Android baseline job prepares a commit-scoped app-data archive once. Each
Android matrix job clean-installs the immutable apps into a fresh AVD, then
restores that archive after `pm clear` before every journey and repetition.
The archive is shared only within that qualification run, not stored in the
fixture repository. Unlike a VM snapshot, this does not restore stale GPU
surfaces, clocks, sockets, or running app work.

The local qualifier mirrors the hosted matrix boundary: each shard gets a
fresh AVD and installation, and restores the run's prepared baseline. Reusing
one emulator across different shards is forbidden because GitHub does not do
so; it can hide startup contamination or invent order-dependent failures that
the hosted jobs cannot reproduce.

## Before Pushing

Check that:

- fixture-free jobs explicitly hide production artifacts;
- fixture jobs fetch only locked subtrees and select only owned tests;
- every dependency is declared in the workflow or package manifest;
- every external wait is bounded and diagnostic;
- relative clocks begin after expensive preparation;
- JUnit summary and upload paths match the workspace-relative nextest paths;
- a readiness adjustment does not weaken a behavioral assertion.
- every candidate journey repetition passes; no retry-to-green result is accepted.
