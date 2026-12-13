# SPDX-FileCopyrightText: 2026 Aerobag contributors
# SPDX-License-Identifier: AGPL-3.0-or-later

import subprocess
from unittest import mock

import pytest

import install_android_sdk as installer


PACKAGES = ["emulator", "system-images;android-34;aosp_atd;x86_64"]


def result(code, output):
    return subprocess.CompletedProcess(["sdkmanager", *PACKAGES], code, stdout=output)


def test_corrupt_sdk_download_recovers_without_replaying_any_test(capsys):
    with mock.patch.object(installer, "run_installer", side_effect=[
        result(1, installer.CORRUPT_DOWNLOAD + ".\n"), result(0, "installed\n"),
    ]) as run, mock.patch.object(installer.time, "sleep") as sleep:
        assert installer.install(PACKAGES) == 0
    assert run.call_count == 2
    for call in run.call_args_list:
        assert call.args == (["sdkmanager", *PACKAGES],)
        assert 0 < call.kwargs["timeout"] <= installer.INSTALL_DEADLINE_SECONDS
    sleep.assert_called_once_with(2)
    output = capsys.readouterr().out
    assert "Corrupt SDK download; retrying" in output
    assert "attempt 2/3" in output


@pytest.mark.parametrize("code,output", [
    (0, "installed\n"), (1, "Failed to find package 'misspelled'\n"),
    (1, "No space left on device\n"), (2, "unknown failure\n"),
])
def test_success_and_unclassified_errors_are_not_retried(code, output):
    with mock.patch.object(installer, "run_installer", return_value=result(code, output)) as run, \
            mock.patch.object(installer.time, "sleep") as sleep:
        assert installer.install(PACKAGES) == code
    assert run.call_count == 1
    sleep.assert_not_called()


def test_persistent_corruption_fails_after_three_attempts():
    with mock.patch.object(installer, "run_installer", return_value=result(1, installer.CORRUPT_DOWNLOAD)) as run, \
            mock.patch.object(installer.time, "sleep") as sleep:
        assert installer.install(PACKAGES) == 1
    assert run.call_count == 3
    assert sleep.call_args_list == [mock.call(2), mock.call(4)]


def test_deadline_is_shared_across_attempts():
    with mock.patch.object(installer, "run_installer", return_value=result(1, installer.CORRUPT_DOWNLOAD)) as run, \
            mock.patch.object(installer.time, "monotonic", side_effect=[0, 0, 599]), \
            mock.patch.object(installer.time, "sleep") as sleep:
        assert installer.install(PACKAGES) == 1
    assert run.call_count == 1
    sleep.assert_not_called()


def test_timeout_retains_output_and_does_not_retry(capsys):
    with mock.patch.object(installer, "run_installer", side_effect=subprocess.TimeoutExpired(
        "sdkmanager", 600, output=b"download still pending\n",
    )) as run:
        assert installer.install(PACKAGES) == 124
    assert run.call_count == 1
    assert "download still pending" in capsys.readouterr().out


@pytest.mark.parametrize("packages", [[], ["--update"], ["--uninstall", "emulator"]])
def test_wrapper_accepts_only_explicit_install_packages(packages):
    with pytest.raises(ValueError):
        installer.install(packages)


def test_progress_is_visible_before_installer_exits(tmp_path, capsys):
    # The child cannot finish until the parent has actually emitted its progress.
    # A communicate()/buffer-until-exit implementation deadlocks this handshake.
    import sys
    acknowledgement = tmp_path / "progress-seen"
    original_print = print

    def acknowledge(*args, **kwargs):
        original_print(*args, **kwargs)
        if args and "Unpacking system.img" in str(args[0]):
            acknowledgement.write_text("seen")

    script = """import pathlib, sys, time
print('Unpacking system.img', flush=True)
ack = pathlib.Path(sys.argv[1])
deadline = time.monotonic() + 5
while not ack.exists():
    if time.monotonic() >= deadline: raise RuntimeError('progress was buffered')
    time.sleep(.01)
print('Installed', flush=True)
"""
    with mock.patch("builtins.print", side_effect=acknowledge):
        completed = installer.run_installer([sys.executable, "-c", script, str(acknowledgement)], timeout=10)
    assert completed.returncode == 0
    output = capsys.readouterr().out
    assert "[SDK +" in output and "Unpacking system.img" in output and "Installed" in output
    assert '"reason": "complete"' in output


def test_deadline_captures_pressure_before_terminating_inherited_pipe(tmp_path, capsys):
    import sys
    pidfile = tmp_path / "descendant.pid"
    # The parent exits successfully while its child retains stdout. The entire
    # install must still respect the deadline and reclaim its private group.
    script = """import subprocess, sys, pathlib
child = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])
pathlib.Path(sys.argv[1]).write_text(str(child.pid))
print('download pending', flush=True)
"""
    with pytest.raises(subprocess.TimeoutExpired) as failure:
        installer.run_installer([sys.executable, "-c", script, str(pidfile)], timeout=1)
    assert "download pending" in failure.value.stdout
    output = capsys.readouterr().out
    assert '"reason": "deadline"' in output
    assert '"resources":' in output
    assert '"output_age_seconds":' in output
    # SIGKILL delivery is asynchronous. Observe kernel process exit instead of
    # racing an immediate /proc state read or sleeping for an assumed duration.
    import os
    import selectors
    try:
        pidfd = os.pidfd_open(int(pidfile.read_text()))
    except ProcessLookupError:
        return
    try:
        with selectors.DefaultSelector() as selector:
            selector.register(pidfd, selectors.EVENT_READ)
            assert selector.select(timeout=5), "installer descendant survived cleanup"
    finally:
        os.close(pidfd)
