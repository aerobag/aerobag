#!/usr/bin/env python3

# SPDX-FileCopyrightText: 2026 Aerobag contributors
# SPDX-License-Identifier: AGPL-3.0-or-later

"""Install SDK dependencies, retrying only a diagnosed corrupt-download failure."""

from __future__ import annotations

from collections import deque
import codecs
import json
import os
import selectors
import signal
import subprocess
import sys
import time

MAX_ATTEMPTS = 3
INSTALL_DEADLINE_SECONDS = 600
CORRUPT_DOWNLOAD = "Error reading Zip content from a SeekableByteChannel"


def pressure_evidence(pid: int) -> dict:
    """Small kernel-owned reads; no recursive scans or diagnostic subprocesses."""
    evidence = {}
    for name, path in {
        "cpu": "/proc/pressure/cpu", "io": "/proc/pressure/io", "memory": "/proc/pressure/memory",
        "process_io": f"/proc/{pid}/io", "process_state": f"/proc/{pid}/stat",
    }.items():
        try:
            with open(path) as source:
                evidence[name] = source.read(4096).strip()
        except OSError as error:
            evidence[name] = {"unavailable": str(error)}
    try:
        stat = os.statvfs(os.environ.get("ANDROID_SDK_ROOT", "/tmp"))
        evidence["free_bytes"] = stat.f_bavail * stat.f_frsize
    except OSError as error:
        evidence["free_bytes"] = {"unavailable": str(error)}
    return evidence


def run_installer(command: list[str], *, timeout: float) -> subprocess.CompletedProcess:
    """Stream timestamped progress and retain bounded evidence before killing a stall.

    The process group owns Java and any descendants holding the output pipe.
    Cleanup never waits indefinitely for those inherited descriptors to close.
    """
    started = time.monotonic()
    deadline = started + timeout
    tail: deque[str] = deque(maxlen=64)  # at most 64 * 4096 decoded characters
    decoder = codecs.getincrementaldecoder("utf-8")(errors="replace")
    pending = ""
    last_output = started
    next_evidence = started + 30
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                               stdin=subprocess.DEVNULL, start_new_session=True)
    assert process.stdout is not None

    def record(reason: str) -> None:
        print("Android SDK evidence: " + json.dumps({
            "reason": reason, "pid": process.pid, "process_returncode": process.poll(), "elapsed_seconds": round(time.monotonic() - started, 3),
            "output_age_seconds": round(time.monotonic() - last_output, 3),
            "command": command, "run_id": os.environ.get("GITHUB_RUN_ID"),
            "run_attempt": os.environ.get("GITHUB_RUN_ATTEMPT"),
            "runner_image": os.environ.get("ImageVersion"),
            "resources": pressure_evidence(process.pid),
        }, sort_keys=True), flush=True)

    def emit(line: str) -> None:
        if line.strip():
            print(f"[SDK +{time.monotonic() - started:.3f}s] {line}", flush=True)

    try:
        with selectors.DefaultSelector() as selector:
            selector.register(process.stdout, selectors.EVENT_READ)
            while selector.get_map():
                now = time.monotonic()
                if now >= deadline:
                    emit(pending)
                    raise subprocess.TimeoutExpired(command, timeout, output="".join(tail))
                if now >= next_evidence:
                    record("progress" if now - last_output < 30 else "no-output")
                    next_evidence = now + 30
                for key, _ in selector.select(min(1, deadline - now)):
                    chunk = os.read(key.fd, 4096)
                    if not chunk:
                        selector.unregister(process.stdout)
                        break
                    last_output = time.monotonic()
                    text = decoder.decode(chunk)
                    tail.append(text)
                    pending += text.replace("\r", "\n")
                    while "\n" in pending:
                        line, pending = pending.split("\n", 1)
                        emit(line)
                    # sdkmanager normally emits line/CR progress; a malformed
                    # unbroken line must not grow the diagnostic buffer forever.
                    if len(pending) >= 4096:
                        emit(pending)
                        pending = ""
            emit(pending + decoder.decode(b"", final=True))
            code = process.wait(timeout=max(0, deadline - time.monotonic()))
            record("complete" if code == 0 else "failed")
            return subprocess.CompletedProcess(command, code, stdout="".join(tail))
    except subprocess.TimeoutExpired as error:
        record("deadline")  # Capture while the blocked owner still exists.
        error.stdout = "".join(tail)
        raise
    finally:
        # A parent may exit while a child still owns stdout. Reclaim the private
        # group on all exits without letting cleanup hide the original failure.
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            print("Android SDK cleanup: process did not exit after SIGKILL within 5s", flush=True)
        process.stdout.close()


def install(packages: list[str]) -> int:
    if not packages or any(package.startswith("-") for package in packages):
        raise ValueError("expected SDK package identifiers, not sdkmanager options")
    command = ["sdkmanager", *packages]
    deadline = time.monotonic() + INSTALL_DEADLINE_SECONDS
    for attempt in range(1, MAX_ATTEMPTS + 1):
        print(f"Android SDK install attempt {attempt}/{MAX_ATTEMPTS}: {packages}", flush=True)
        try:
            result = run_installer(command, timeout=max(0, deadline - time.monotonic()))
        except subprocess.TimeoutExpired as error:
            output = error.stdout or b""
            print(output.decode(errors="replace") if isinstance(output, bytes) else output, flush=True)
            print("Android SDK install exceeded its total deadline; not retrying", file=sys.stderr)
            return 124
        except OSError as error:
            print(f"Android SDK installer unavailable: {error}", file=sys.stderr)
            return 127
        if result.returncode == 0:
            return 0
        if CORRUPT_DOWNLOAD not in result.stdout or attempt == MAX_ATTEMPTS:
            return result.returncode
        delay = 2 ** attempt
        if time.monotonic() + delay >= deadline:
            return result.returncode
        # sdkmanager owns package-install transactions and their scratch files.
        # Do not delete or uninstall an existing SDK to recover a download.
        print(f"Corrupt SDK download; retrying dependency installation in {delay}s", flush=True)
        time.sleep(delay)
    raise AssertionError("unreachable")


if __name__ == "__main__":
    try:
        raise SystemExit(install(sys.argv[1:]))
    except ValueError as error:
        print(error, file=sys.stderr)
        raise SystemExit(2)
