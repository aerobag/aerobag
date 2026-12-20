# Android Prototype

This is the Android mirror of the web `Content` prototype slice.

Current goals:
- native Kotlin/Compose shell
- same sample plan semantics as the web prototype
- same policy choices
- same inventory modes
- same content-satisfaction result

## Device GPS

The foreground service listens to `LocationManager.GPS_PROVIDER` only. A
high-accuracy request to a fused provider is not equivalent: the provider
can keep supplying estimates without satellite reception. The GNSS provider
still reports device solutions, not independently verified measurements.

The generated native input carries the original fix UTC, elapsed-realtime
stamps at measurement, callback and delivery, accuracy fields, both heights
(when available), MSL conversion provenance, and the latest asynchronous
satellite count with its own timestamp. Core ages a fix from the measurement,
not delivery, and owns expiry, loss of guidance and reacquisition. Reacquiring
after a gap does not imply flying a line between the two fixes. A bearing is
track, not heading. Ellipsoid height is not MSL. Cabin pressure is an
independent observation and is never used to fill in missing GPS altitude.

With GPS capture enabled, `aerobag-gps-capture.jsonl` includes the native input
alongside each accepted navigation sample. Pressure readings and rejected fixes
are diagnostic records, not positions for replay.

## Build Notes

This project is intended to use a modern Gradle wrapper and Android SDK.

The system `gradle` package on this machine is expected to be too old for Compose.
Use it only to bootstrap a wrapper if needed.

## Likely Requirements

- Java 17
- Android SDK
- Android platform/build-tools matching `compileSdk`
- modern Gradle wrapper
- `adb`
- emulator or physical device

## Current Status

The source scaffold is in place.
If the full Android toolchain is not yet installed, expect build/run to be blocked until:
- Java is installed
- wrapper is generated
- Android SDK is configured
