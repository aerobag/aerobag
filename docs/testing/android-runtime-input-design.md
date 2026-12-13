# Versioned Android E2E runtime input

Status: implementation design, December 13, 2026. The interaction/diagnostic
patch does not yet change runtime distribution. This design is the separate
provisioning change recommended by the CI retrospective.

## Chosen boundary

Publish immutable, checksum-verified **runtime archives**, not running emulator
snapshots. Each contains the emulator, platform-tools and one system image.
Keep the three existing profiles: API 34 AOSP ATD for native shared/map/layer
journeys, Google ATD for first-plate rendering, and Google APIs for Chrome.
The Chrome APK/version comes from the pinned Google APIs image. Desktop Chrome
continues to use its existing separate pin.

A checked-in lock must identify the archive digest/size, profile, exact package
revisions/build IDs, upstream archive digests and bundled Chrome version/APK
hash. The first candidate should reproduce the runtime used in the investigations:
emulator 37.3.10 build 16970787 and API 34 AOSP ATD revision 1 were verified in
local `source.properties`. Resolve and verify the other image/platform-tools/
Chrome bytes from their actual archives before creating the lock; a name like
`system-images;android-34;google_apis;x86_64` alone is not a pin.

## Producer and consumers

A dedicated manual producer resolves approved upstream packages in an empty SDK,
verifies upstream digests and package metadata, inventories Chrome, and emits
one archive plus receipt per profile. Store them in the existing artifact
repository's release mechanism under immutable digests, independently of app
releases. Retention must cover every checked-in lock that a retained qualification
harness can still select. Keep the input license notices with the archive.

A single installer shared by local qualification and the hosted composite action
accepts only a profile from the lock. It validates SHA-256 before extraction,
rejects traversal/symlink escapes, extracts into a temporary directory, validates
installed metadata and Chrome identity, then atomically marks the directory
ready. It writes a receipt containing the lock digest, runtime digest, actual
versions and cache outcome. Archive caches are keyed by complete digest and
have no fallback restore key. A corrupted cache is an explicit setup failure;
never continue with whatever SDK happens to be on PATH.

Do not copy the entire build SDK or compiler caches into emulator consumers.
Preserve the existing safe hosted-only cleanup and disk-statistics policy.
The lock determines read-only runtime bytes; every job/shard still creates fresh
AVD userdata and owns its ports. The existing app-data baseline can be restored
only after validating matching app/fixture contracts. It is not an Android VM
snapshot and does not preserve GPU surfaces, sockets or clocks.

## Qualification/update canary

An update PR includes both old/new receipts and runs these once on a hosted
runner for each profile, before broad journey qualification:

1. Cold install with caches disabled: verify archive bytes, install duration,
   peak required disk budget, final package metadata and no implicit SDK download.
2. Cache-hit install: the same validation/receipt, with archive and extracted
   content corruption cases proving rejection. Compare measured duration and
   network requests with the cold path; do not estimate savings from a warm SDK.
3. Fresh boot: complete the existing display/theme/window/network initialization
   barriers and preserve their timings.
4. Chrome profile: launch `about:blank`, await a renderer task and animation frame,
   then run the existing live-feed startup journey with its early trace. Record
   browser PID/version and graphics backend. Background service isolation remains.
5. Native profiles: run the normal first-plate smoke on Google ATD and an ordinary
   physical row/chooser interaction on AOSP ATD, then the existing map/layer smokes
   and shared journey matrix with unchanged response budgets.

Any canary failure keeps the new lock unqualified. Updating the lock is an
explicit change; no scheduled job resolves “latest” or silently updates Chrome.
Rollback selects the previous lock/digests and runs normal qualification. The
runtime receipt is attached to setup failures and journey results, and referenced
from the first-attempt ledger. This makes attribution possible without claiming
that pinning eliminates host scheduling or GPU stalls.

## Implementation acceptance

The follow-up provisioning patch needs the producer, reviewed lock with real
hashes, shared verified installer, cold/cache measurements, and canary receipts
before switching the hosted action. The current SDK diagnostic improvement is
useful on the cold producer path too. No client/server contract or release-version
change is needed for this test-infrastructure work.
