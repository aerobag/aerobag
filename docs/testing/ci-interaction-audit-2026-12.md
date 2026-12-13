# December 2026 journey audit

The recurring construction error was accepting evidence from an earlier stage:
menu visibility before focus, closure before model/layout, or any revision change
instead of the requested result. A longer deadline cannot repair a predicate
that has already accepted the wrong state.

## Scope and enforcement

The audit starts with every shared release-journey implementation, its helper
modules, the legacy native smoke entrypoint, cloud peers, and driver boundaries.
`node tools/e2e/journey-structure-audit.mjs --inventory` emits the current file,
function, line, method and description for each runtime interaction/observation
and direct `performTransition`/`nativeTransition` call. Run it through the prepared
web workspace, as the cheap preflight does, to use the locked TypeScript parser.
The inventory is generated from source rather than a stale list of line numbers.

Consumer discovery scans `tools/e2e` and `ui/web-app/scripts`, including nested
helpers. A newly discovered consumer missing from `AUDITED_JOURNEY_FILES` fails
the ordinary harness tests. Discovery found `first-use-startup.mjs` and
`live-feed-cutover-journey.mjs` missing from the old manual list. The latter had
an unguarded Back action; it now observes the inspector's actual dismissal.
The transition runner, runtime and low-level Android transport are mechanism
owners, separately exercised by their contract tests.

Known chooser/row/folder launchers must use `openControl` or `openOption`.
TAC reference IDs belong to `openTacReferenceDocument`; a second independent
copy fails the audit even if its description or local variable changes.
Opening-target resolvers are read-only, including named local callbacks.
The existing prohibitions on input inside observations, raw input outside an
act phase, anonymous timeouts, and fixed sleeps remain in force.

`openControl` accepts a control ID or an asynchronous ID resolver. The owner
requires `driver.readAction` before completing the opening transition. It
retains the target ID and readiness result in timeout evidence. Its JavaScript
implementation is TypeScript checked, with negative compile cases for boolean
and visible-element substitutes. The runtime validates resolver results too.
This is a narrow checked interface, not a conversion of the whole JavaScript
harness to TypeScript. Structural audits cover the consumers. Neither types nor
AST rules can prove that an arbitrary predicate describes the right product
behavior; controlled ordering and real-platform runs provide that evidence.

## Reviewed interaction families

| Family | Completion and audit result |
| --- | --- |
| TAC reference | Both callers use one owner; opening waits for the actionable accessory, then navigation requires the plate page. The old duplicate failed the controlled 3.5-second focus schedule. |
| Tray/picker opening | Shared readiness owner covers plate selectors/load choices, altitude alternatives, ownship Replay, radar controls, row actions, procedure choices/transitions and plate folder tiles. Dynamic targets are re-read after replacement. |
| Closing fixed-value selection | Existing `selectClosingTrayOption` requires closure **and** the exact requested launcher value. Tests retain selection-during-readiness, reverse update order, wrong selection, lost click and stale prepared plate cases. |
| Non-closing selections/toggles | `openOption` already owns actionable choices. `chooseOption` now forwards the caller's acceptance predicate instead of silently dropping it. Persistent layer choices still prove their selected state. |
| Flight-plan navigation | Row activation and Direct-To require menu closure plus the requested row UID in rendered guidance. NEXT retains exact from/to UIDs. The arbitrary changed-string Direct-To check is removed. Legacy native destination activation also checks its exact target and closure. |
| Plan removal | Remove/trim complete on the expected ordered rows plus menu closure. The baseline is captured before opening the web menu, whose broad row projection also contains menu controls. Procedure removal observes its specific row's absence rather than any session revision. |
| Procedure replacement | Choice/transition opening waits for actionable controls. Selection requires picker closure and the requested rendered procedure row; the existing replacement-transaction regression remains. |
| Resource acquisition | Offline catalog refresh retains the applied `fetchedAt`/loading contract; sync distinguishes request initiation from completed installation; wind acquisition retains explicit acquisition/installed-forecast states. No longer network wait was substituted for UI feedback. |
| Plate gestures/resources | Existing owner checks same-document identity, numeric direction, initialized image geometry and closed folder. Production React/Compose replacement/remount tests and physical-input tests remain part of cheap preflight. |
| Modal/page opening and dismissal | Read-only content can complete on rendered content; interactive surfaces require actionable content. Back completion requires actual dismissal. Native search/settings/layer actions and cloud peer inputs use action readiness. |
| Replay/live feeds | Explicit seeks while paused establish frame identity; playback advancement and animation remain separate requirements. The cutover helper now proves dismissal before weather inspection. |
| Baseline sampling | The four existing `stable` calls capture chart viewport, initial airport scroll position, read-notice status presence and cloud UI-action revision. They are baseline/convergence observations, not authorization for input. Their samples do not prove future quiescence. Actions still use rendered readiness and semantic completion. |

The baseline sampling and arbitrary custom predicates remain reasons to require
owner-level review for future changes. This audit does not claim that every
possible ordering is statically excluded, or that emulator/render-thread stalls
are fixed. A slow physical renderer can still legitimately miss the unchanged
response deadline.

## Evidence

Controlled tests use the real transition runner and a virtual observation clock.
They hold focus beyond the next-action readiness budget, replace a target before
focus, separate closure and guidance, reject wrong/missing results, lose input,
and propagate observation failures. Input remains single-shot. `chooseOption`
tests preserve the rejected raw state and prove its predicate is actually used.
The old TAC duplicate, old Direct-To closure-only completion and dropped chooser
predicate fail these schedules.

Older predicate-focused models remain useful for values and identity but are not
claimed as ordering proof. Their adapters now understand the shared opener;
new ordering regressions do not replace the transition runner with a stub.

Native result creation now initializes its artifact list. A missing local fixture
exposed that the old failure path could replace the initiating exception with
`Cannot read properties of undefined (reading 'push')`. The regression uses the
actual native result factory, and a subsequent real missing-file failure retained
its original `adb push` error and diagnostics. Local smoke testing also detected
an unsupported observation-option override in this patch; it now uses the
producer-owned `readAction` API, with a controlled regression enforcing that
boundary. Local fixture mistakes are not attributed to the application.

Verification receipts for this change are recorded in the accompanying commit
and hosted runs. Local evidence and the generated caller inventory are retained
under `/tmp/aerobag-ci-hardening-20261213` on the repair workstation.

## First-attempt reporting and setup evidence

`tools/ci/ci_failure_ledger.py --since YYYY-MM-DD --until YYYY-MM-DD --output FILE`
is read-only and requires authenticated `gh`. It paginates runs/jobs, fetches
attempt 1 even after a successful rerun, and preserves failed step names and
links. Cancellation and pending work are reported separately from terminal
first-attempt success/failure. The filtered GitHub 1000-run cap is an error;
shorten the window rather than publish a truncated rate.

Optional `--annotations docs/testing/ci-failure-investigations.json` keeps
observations separate from attributed family, confidence and disposition.
Valid dispositions are fix, mitigation, diagnostics, recovery and unresolved.
Unknown app/harness/fixture/runtime identities stay unknown; a server workflow
SHA must not be relabeled as the retained client's SHA. Retrieve the run's
qualification manifest and runtime receipt when investigating those identities.
Rates count workflow runs, not jobs or individual defects; a mixed run can
contain multiple independent problems.

The December 12–13 collection contained 10 runs: 9 terminal first attempts,
3 reds, 1 canceled run and 1 red later recovered by rerun. This small selected
window demonstrates preservation, not a long-term reliability estimate.

SDK installation now streams timestamped output and records bounded kernel
pressure/free-space/process evidence every 30 seconds and before timeout cleanup.
A private process group prevents an exited parent with a child holding stdout
from causing an unbounded output wait. Controlled real-child tests verify
progress appears before exit and descendant cleanup is observed through the
kernel's process-exit event. The total 600-second budget and narrowly classified
corrupt-download retry policy are unchanged. This improves evidence and cleanup;
it does not establish the cause of the December 13 host stall.
