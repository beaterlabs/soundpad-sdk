"""Interactive launcher for one explicitly selected M8 case."""
import argparse
from contextlib import contextmanager
import csv
from dataclasses import dataclass
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import threading
import time

import m8_fixtures

ROOT = Path(__file__).resolve().parents[1]
DEADLINE = 60.0
REAP = 5.0
CAPTURE = 32 * 1024
FLAGS = ("--exact", "--ignored", "--nocapture", "--test-threads=1")
CI_NAMES = ("CI", "GITHUB_ACTIONS", "TF_BUILD", "GITLAB_CI", "JENKINS_URL",
            "TEAMCITY_VERSION", "BUILDKITE", "APPVEYOR", "CIRCLECI")
TOOLCHAINS = ("1.100.1", "1.88.0")
PUBLIC_SMOKE = "client::tests::win_lifecycle::live_tier2_public_client_readonly_smoke"
PRIVATE_PREFIX = "transport::windows::tests::probes::"
CASE_SELECTORS = {
    ("I-29", "product-version"): "live_product_version",
    ("I-30", "remote-control-version"): "live_remote_control_version",
    ("I-41", "responsive"): "live_responsive_ping",
    ("I-58", "trial-status"): "live_trial_status",
    ("M82-SMOKE", "public-client"): PUBLIC_SMOKE,
    ("M82-FRAMING", "identification"): PRIVATE_PREFIX + "live_tier2_readonly_steam_framing_and_version_identification",
    ("M82-FRAMING", "anonymous"): PRIVATE_PREFIX + "live_tier2_readonly_steam_framing_and_version_anonymous",
    ("M82-FRAMING", "version-chunks"): PRIVATE_PREFIX + "live_tier2_p01_small_read_buffer_checks",
}
PRODUCT = "4.0.35"
RC = "1.1.2"
STEAM_IMAGE = "7c3249269bd6f33f6826a002b41b93c9f0fdb69b1c32b3d0f47aa039feadab4b"


def scenario_catalog():
    with (ROOT / "tests/fixtures/m8-scenarios.tsv").open(newline="", encoding="utf-8") as stream:
        rows = list(csv.DictReader(stream, delimiter="\t"))
    by_case = {(row["case"], row["subcase"]): row for row in rows}
    if len(by_case) != len(rows):
        raise ValueError("duplicate fixture selection")
    return by_case


class Denied(Exception):
    """A fixed diagnostic code safe for a qualification record."""


def require(condition, reason):
    if not condition:
        raise Denied(reason)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def wait_until(child, deadline):
    while (remaining := deadline - time.monotonic()) > 0:
        try:
            child.wait(timeout=remaining)
            return time.monotonic() <= deadline
        except subprocess.TimeoutExpired:
            continue
    return False


def stop_child(child, deadline):
    if child.poll() is None:
        try:
            child.kill()
        except OSError:
            if child.poll() is None:
                return False
    return child.poll() is not None or wait_until(child, deadline)


@dataclass
class ChildResult:
    exit_code: int | None
    timed_out: bool
    reaped: bool
    output_complete: bool
    grant_delivered: bool
    dropped_bytes: int
    elapsed_seconds: float
    output: bytes


def supervise(command, *, grant=None, env=None, timeout=DEADLINE, reap_budget=REAP):
    """Contain only the direct child. Raw output never leaves this process."""
    start = time.monotonic()
    deadline = start + timeout
    child = subprocess.Popen(
        command, cwd=ROOT, env=env, shell=False, bufsize=0, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, stdin=subprocess.PIPE if grant else subprocess.DEVNULL,
    )
    captured = bytearray()
    dropped = 0
    read_ok = False
    input_ok = grant is None
    lock = threading.Lock()

    def drain():
        nonlocal dropped, read_ok
        try:
            with child.stdout as stream:
                while piece := stream.read(4096):
                    with lock:
                        keep = min(len(piece), CAPTURE - len(captured))
                        captured.extend(piece[:keep])
                        dropped += len(piece) - keep
            read_ok = True
        except OSError:
            pass

    def send(record):
        nonlocal input_ok
        try:
            with child.stdin as stream:
                input_ok = stream.write(record) == len(record)
        except OSError:
            pass

    reader = threading.Thread(target=drain, daemon=True)
    writer = None
    try:
        reader.start()
        if grant is not None:
            record = grant(child.pid)
            require(0 < len(record) <= 512, "grant_size")
            writer = threading.Thread(target=send, args=(record,), daemon=True)
            writer.start()
        timed_out = not wait_until(child, deadline)
        cleanup_end = time.monotonic() + reap_budget if timed_out else deadline
        reaped = stop_child(child, cleanup_end) if timed_out else True
        # EOF can be withheld by an inherited handle. Never wait indefinitely
        # for a pipe reader or writer, and do not close their pipe under a lock.
        join_end = min(cleanup_end, time.monotonic() + reap_budget)
        reader.join(max(0.0, join_end - time.monotonic()))
        if writer is not None:
            writer.join(max(0.0, join_end - time.monotonic()))
    except BaseException:
        stop_child(child, time.monotonic() + reap_budget)
        raise
    with lock:
        return ChildResult(child.returncode, timed_out, reaped, not reader.is_alive() and read_ok,
                           input_ok and (writer is None or not writer.is_alive()), dropped,
                           time.monotonic() - start, bytes(captured))


def grant_bytes(case, subcase, selector, revision, toolchain, child_pid, expires):
    fields = ("M8LIVE1", case, subcase, selector, "read-only", "steam-paid", "629520",
              "25351065", PRODUCT, RC, "false", STEAM_IMAGE, "no-library", revision,
              toolchain, str(child_pid), str(expires))
    return ("|".join(fields) + "\n").encode("ascii")


def fixture_grant(case, subcase, selector, effect, identity, revision, toolchain, child_pid, expires):
    fields = ("M8FIX1", case, subcase, selector, effect, "steam-paid", "629520", "25351065",
              PRODUCT, RC, "false", STEAM_IMAGE, identity, revision, toolchain, str(child_pid), str(expires))
    return ("|".join(fields) + "\n").encode("ascii")


def bounded_output(command, reason):
    result = supervise(command, timeout=8)
    require(result.exit_code == 0 and result.reaped and not result.timed_out
            and result.output_complete and not result.dropped_bytes, reason)
    return result.output.decode("utf-8").strip()


def git(*args):
    return bounded_output(["git", "--no-optional-locks", *args], "git_metadata_unavailable")


def compiler(toolchain):
    path = Path(bounded_output(["rustup", "which", "--toolchain", toolchain, "rustc"], "compiler_unavailable"))
    info = bounded_output([str(path), "-vV"], "compiler_unavailable")
    require(re.search(rf"(?m)^release: {re.escape(toolchain)}$", info)
            and re.search(r"(?m)^host: x86_64-pc-windows-msvc$", info), "compiler_identity_mismatch")
    revision = re.findall(r"(?m)^commit-hash: ([a-f0-9]{40})$", info)
    require(len(revision) == 1, "compiler_commit_unavailable")
    return {"version": toolchain, "rustc_commit": revision[0], "rustc_sha256": digest(path)}


def metadata():
    script = r"""
    $ErrorActionPreference = 'Stop'
    $all = @(Get-Process -Name 'Soundpad*' -ErrorAction SilentlyContinue)
    $ui = @($all | Where-Object ProcessName -eq 'Soundpad')
    $services = @($all | Where-Object ProcessName -eq 'SoundpadService')
    $compilers = @(Get-Process -Name 'cargo','rustc','cl','link','lld-link' -ErrorAction SilentlyContinue)
    $here = (Get-Process -Id $PID).SessionId
    if ($ui.Count -ne 1 -or $services.Count -gt 1 -or $all.Count -ne ($ui.Count + $services.Count) -or
        $compilers.Count -ne 0 -or $ui[0].SessionId -ne $here -or !$ui[0].Path -or
        ($services.Count -eq 1 -and $services[0].SessionId -ne $here)) { exit 4 }
    $fi = (Get-Item -LiteralPath $ui[0].Path).VersionInfo
    [pscustomobject]@{
        pid=$ui[0].Id; started=$ui[0].StartTime.ToUniversalTime().ToString('o'); session=$here;
        image=$ui[0].Path; product=$fi.ProductVersion; file=$fi.FileVersion;
        architecture=[System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString();
        service=if ($services.Count -eq 1) { $services[0].Id } else { $null }
    } | ConvertTo-Json -Compress
    """
    output = bounded_output(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", script],
                            "process_or_compiler_precondition")
    return json.loads(output)


def verify_profile():
    snapshot = metadata()
    require(snapshot["architecture"] == "X64" and snapshot["product"] == snapshot["file"] == PRODUCT,
            "profile_version_or_architecture")
    image = Path(snapshot["image"]).resolve(strict=True)
    common = image.parent.parent
    library = common.parent
    require(image.name.lower() == "soundpad.exe" and common.name.lower() == "common"
            and library.name.lower() == "steamapps", "steam_image_layout")
    require(digest(image) == STEAM_IMAGE, "steam_image_digest_mismatch")
    with (library / "appmanifest_629520.acf").open("rb") as stream:
        contents = stream.read(256 * 1024 + 1)
    require(len(contents) <= 256 * 1024, "steam_manifest_size")
    fields = re.findall(r'(?m)^[ \t]*"(appid|name|installdir|buildid)"[ \t]+"([^"\r\n]*)"',
                        contents.decode("utf-8-sig"))
    values = dict(fields)
    require(len(fields) == len(values) == 4 and values.get("appid") == "629520"
            and values.get("buildid") == "25351065" and values.get("name", "").lower() == "soundpad"
            and values.get("installdir", "").lower() == image.parent.name.lower(), "steam_manifest_mismatch")
    require(metadata() == snapshot, "process_snapshot_changed")
    return snapshot


def store_result(path, record):
    # Exclusive creation prevents overwriting earlier attempts.
    with path.open("x", encoding="utf-8") as stream:
        json.dump(record, stream, indent=2)
        stream.write("\n")


def inspect(result, selection, selector):
    case, subcase = selection
    output = result.output.decode("utf-8", errors="replace")
    connects = len(re.findall(r"\bM8_CONNECT\r?$", output, re.M))
    expected_connects = 3 if subcase == "version-chunks" else 1
    settlement = len(re.findall(r"\bM8_SETTLEMENT confirmed\r?$", output, re.M)) == 1
    complete = result.reaped and result.output_complete and not result.timed_out and result.dropped_bytes == 0
    selected = (len(re.findall(r"(?m)^running 1 test\r?$", output)) == 1
                and len(re.findall(r"(?m)^test " + re.escape(selector) + r" \.\.\.", output)) == 1)
    record = {
        "exit_code": result.exit_code, "timed_out": result.timed_out, "child_reaped": result.reaped,
        "diagnostics_complete": result.output_complete, "diagnostic_bytes_kept": len(result.output),
        "diagnostic_bytes_discarded": result.dropped_bytes, "grant_delivered": result.grant_delivered,
        "elapsed_seconds": round(result.elapsed_seconds, 6), "connect_attempts_observed": connects,
        "settlement": "confirmed" if complete and result.grant_delivered and selected
        and settlement and 1 <= connects <= expected_connects else "unconfirmed",
        "outcome": "failed",
    }
    markers = re.findall(r"\bM8_(?:GATE_DENIED|CASE_FAILED) ([a-z_]{1,48})\b", output)
    known_markers = {
        "ci_denied", "unsupported_platform", "exact_selection_required", "interactive_launcher_required",
        "unbound_test_build", "unbound_test_toolchain", "redirected_grant_required", "grant_input_timeout",
        "grant_input_error", "grant_reader_start_failed", "grant_too_large", "malformed_grant",
        "grant_does_not_match_selection_or_profile", "grant_child_mismatch", "invalid_grant_lifetime", "synthetic_connector_disabled",
        "runtime", "connect", "shutdown", "query", "observation_mismatch", "ping", "ping_mismatch",
        "product_version", "product_mismatch", "rc_version", "rc_mismatch", "trial_status", "trial_mismatch",
    }
    known_markers.update({"fixture_case_unavailable", "fixture_path_invalid", "fixture_grant_required",
                          "fixture_identity_invalid", "fixture_precondition", "campaign_permit_required",
                          "campaign_volume_baseline_unavailable", "no_fixture_category"})
    if markers and markers[0] in known_markers:
        record["child_failure_stage"] = markers[0]
    if selector == "live_fixture_query" and complete and selected and result.grant_delivered:
        commands = re.findall(r"(?m)^M8_UNKNOWN_READ ([A-Za-z]{1,32})\r?$", output)
        if len(commands) == 1:
            record["unknown_read_value"] = commands[0]
        typed = re.findall(r"(?m)^M8_READ_PROTOCOL (UnknownValue|InvalidXml|AmbiguousResponse)\|([A-Za-z]{1,32})\r?$", output)
        if len(typed) == 1:
            kind, command = typed[0]
            record["read_protocol_failure"] = {"kind": kind, "command": command}
        application = re.findall(r"(?m)^M8_READ_APPLICATION (\d{1,5})\|([A-Za-z]{1,32})\r?$", output)
        if len(application) == 1:
            code, command = application[0]
            record["read_application_failure"] = {"code": int(code), "command": command}
    if selection == ("I-31", "unicode-path") and complete and selected and result.grant_delivered:
        typed = re.findall(
            r"(?m)^M8_APPEND_ERROR (baseline-read|append|post-append-read)\|([A-Za-z]{1,30})\|"
            r"([A-Za-z]{1,25})\|(NotSent|MayHaveExecuted)\|([A-Za-z0-9_(),:{} ]{1,160})\|"
            r"(\d{1,5})\|(\d{1,10})\r?$",
            output,
        )
        if len(typed) == 1:
            step, command, stage, delivery, kind, application, win32 = typed[0]
            record["sdk_error"] = {"step": step, "command": command, "stage": stage,
                                   "delivery": delivery, "kind": kind,
                                   "application_code": int(application) or None,
                                   "win32_code": int(win32) or None}
    certainty = re.findall(r"(?m)\bM8_DELIVERY (not-sent|possibly-executed)\r?$", output)
    if len(certainty) == 1:
        record["delivery"] = certainty[0]
    elif selector == "live_fixture_mutation":
        record["delivery"] = "possibly-executed" if result.grant_delivered else "unconfirmed"
    if selector in ("live_fixture_query", "live_fixture_mutation") and complete and selected:
        names = "position_ms|duration_ms|capture_ms|capture_peak|sound_count|title_length|status_length|category_count|volume_before"
        names += "|title_fixture_marker|title_product_marker|recording_position_nonzero|recording_peak_nonzero|category_sound_entries|category_icon_fields"
        volume_case = selection == ("I-39", "campaign-restore-mid") and result.grant_delivered
        if volume_case:
            names += "|volume_after_set|volume_after_restore|muted_after_set|muted_after_restore|stopped_after_restore|library_after_restore"
            steps = re.findall(r"(?m)^M8_VOLUME_ACK (set|restore)\r?$", output)
            if steps in (["set"], ["set", "restore"]):
                record["volume_acknowledged_writes"] = steps
        if selection == ("I-40", "campaign-mute-round-trip") and result.grant_delivered:
            names += r"|mute_(?:(?:volume_|stopped_)?after_(?:set|restore)|library_after_restore)"
            steps = re.findall(r"(?m)^M8_MUTE_ACK (set|restore)\r?$", output)
            if steps in (["set"], ["set", "restore"]):
                record["mute_acknowledged_writes"] = steps
        measurements = re.findall(
            rf"(?m)^M8_MEASURE ({names}) (-?\d{{1,20}})\r?$",
            output,
        )
        if measurements and len(dict(measurements)) == len(measurements):
            record["measurements"] = {name: int(value) for name, value in measurements}
    if not complete or not result.grant_delivered or result.exit_code != 0:
        if result.timed_out:
            record["reason"] = "child_deadline"
        elif not complete:
            record["reason"] = "child_evidence_incomplete"
        elif not result.grant_delivered:
            record["reason"] = "grant_delivery_failed"
        else:
            record["reason"] = "child_failed"
        return record
    try:
        require(selected and len(re.findall(r"(?m)^test result: ok\. 1 passed; 0 failed; 0 ignored;", output)) == 1,
                "libtest_selection_or_result_missing")
        require(connects == expected_connects and settlement, "settlement_or_dispatch_missing")
        if selector in ("live_fixture_query", "live_fixture_mutation"):
            require(re.findall(r"\bM8_FIXTURE_RESULT ([^\r\n]+)", output) == [f"{case} {subcase}"],
                    "fixture_result_mismatch")
            record["observation"] = "sdk-case-passed"
            record["delivery"] = "reply-observed"
        elif case in ("I-29", "I-30", "I-41", "I-58"):
            value = {"I-29": PRODUCT, "I-30": RC, "I-41": "acknowledged", "I-58": "false"}[case]
            require(re.findall(r"\bM8_RESULT ([^\r\n]+)", output) == [value], "typed_result_mismatch")
            record["observation"] = value
        elif subcase == "public-client":
            observations = re.findall(r"\bLIVE_M4_CLIENT_SMOKE ([^\r\n]+)", output)
            require(observations == [f"product_version={PRODUCT} rc_version={RC} is_trial=false"], "smoke_mismatch")
            record["observation"] = {"product": PRODUCT, "rc": RC, "is_trial": False}
        elif subcase == "version-chunks":
            chunks = [tuple(map(int, row)) for row in re.findall(
                r"\bP01_CHUNK_TEST chunk_dma=(\d+) r1_chunks=(\d+) r1_bytes=(\d+) r2_chunks=(\d+) r2_bytes=(\d+)\r?$", output, re.M
            )]
            require([row[0] for row in chunks] == [1, 32, 4096], "version_buffer_selection_mismatch")
            _, _, rc_total, _, product_total = chunks[0]
            for size, rc_parts, rc_bytes, product_parts, product_bytes in chunks:
                require((rc_bytes, product_bytes) == (rc_total, product_total) and rc_bytes > 0 and product_bytes > 0
                        and rc_parts == (rc_bytes + size - 1)//size and product_parts == (product_bytes + size - 1)//size,
                        "version_framing_mismatch")
            record["version_chunks"] = [dict(zip(("buffer", "rc_chunks", "rc_bytes", "product_chunks", "product_bytes"), row)) for row in chunks]
        else:
            probes = re.findall(
                r"\bLIVE_PROBE qos=(Identification|Anonymous) pipe_flags=0x([0-9a-fA-F]+) server_out_buf=(\d+) "
                r"server_in_buf=(\d+) read_mode=0x([0-9a-fA-F]+) instances=(\d+) alive_bytes=(\d+) "
                r"rc=RemoteControlVersion rc_bytes=(\d+) rc_chunks=(\d+) ver=ProductVersion "
                r"ver_bytes=(\d+) trial=Flag trial_bytes=(\d+)\r?$", output, re.M,
            )
            require(len(probes) == 1, "qos_observation_missing")
            qos, flags, outgoing, incoming, read_mode, instances, ack, rc_bytes, rc_chunks, product_bytes, trial_bytes = probes[0]
            require(qos.lower() == subcase and int(flags, 16) & 4 and int(read_mode, 16) & 2
                    and min(map(int, (ack, rc_bytes, product_bytes, trial_bytes))) > 0
                    and int(rc_chunks) == (int(rc_bytes) + 4095)//4096, "qos_or_message_mode_mismatch")
            record["qos"] = {"mode": qos, "pipe_flags": int(flags, 16), "read_mode": int(read_mode, 16),
                             "server_in": int(incoming), "server_out": int(outgoing), "instances": int(instances),
                             "ack_bytes": int(ack), "rc_bytes": int(rc_bytes), "rc_chunks": int(rc_chunks),
                             "product_bytes": int(product_bytes), "trial_bytes": int(trial_bytes)}
        record["outcome"] = "passed"
    except Denied as error:
        record["reason"] = str(error)
    return record


@contextmanager
def campaign(parent):
    failure = parent / "first-failure.json"
    active = parent / ".active-invocation"
    attempted = active / "child-attempted"
    require(not failure.exists(), "prior_failure_requires_disposition")
    try:
        active.mkdir()
    except FileExistsError as error:
        raise Denied("campaign_invocation_active") from error
    try:
        require(not failure.exists(), "prior_failure_requires_disposition")
        yield failure, attempted
    except BaseException:
        if not attempted.exists():
            active.rmdir()
        raise
    else:
        attempted.unlink(missing_ok=True)
        active.rmdir()


def launch(args, permit=None):
    require(not any(name in os.environ for name in CI_NAMES), "ci_denied")
    require(permit is not None or sys.stdin.isatty(), "interactive_terminal_required")
    require(sys.platform == "win32" and sys.getwindowsversion().build >= 22000, "windows_11_required")
    selection = args.case, args.subcase
    selector = CASE_SELECTORS.get(selection)
    scenario = None
    fixture_identity = None
    if selector is None:
        scenario = scenario_catalog().get(selection)
        require(scenario is not None and scenario["setup"] == "fixture", "case_or_subcase_not_enabled")
        require(permit is not None or not args.subcase.startswith("campaign-"),
                "campaign_permit_required")
        require(args.fixture_root is not None, "disposable_fixture_required")
        require(scenario["effect"] in ("read-only", "mutation"), "unknown_fixture_effect")
        require(scenario["effect"] != "mutation" or args.mutation, "separate_mutation_opt_in_required")
        args.fixture_root = args.fixture_root.resolve(strict=True)
        require(not args.fixture_root.is_relative_to(ROOT), "fixture_must_be_outside_checkout")
        fixture_identity = m8_fixtures.verify(args.fixture_root)
        selector = "live_fixture_mutation" if scenario["effect"] == "mutation" else "live_fixture_query"
    require(selector is not None, "case_or_subcase_not_enabled")
    require(args.profile == "steam-paid", "profile_not_enabled")
    revision = git("rev-parse", "HEAD")
    require(re.fullmatch("[a-f0-9]{40}", revision) and not git("status", "--porcelain=v1", "--untracked-files=all"),
            "clean_committed_revision_required")
    binary = args.exe.resolve(strict=True)
    require(binary.suffix.lower() == ".exe" and not binary.is_relative_to(ROOT) and digest(binary) == args.sha256,
            "scratch_test_executable_digest_mismatch")
    destination = args.evidence_directory.resolve()
    require(destination.parent.is_dir() and not destination.is_relative_to(ROOT) and not destination.exists(),
            "new_evidence_directory_outside_checkout_required")
    with campaign(destination.parent) as (failure, attempted):
        if permit is not None:
            permit.check(args, selector, scenario, fixture_identity, revision)
        return execute(args, selection, selector, scenario, fixture_identity, revision, binary, destination,
                       failure, attempted, permit)


def execute(args, selection, selector, scenario, fixture_identity, revision, binary, destination,
            failure, attempted, permit=None):
    effect = scenario["effect"] if scenario else "read-only"
    print(f"One {effect} case {args.case}/{args.subcase} on {args.profile} build 25351065 using Rust {args.toolchain}.")
    print(f"Expected product {PRODUCT}, RC {RC}, revision {revision}.")
    print("Confirm the manually launched paid Steam instance is the only one serving the endpoint and the RC prerequisite is supported by the approved build evidence.")
    phrase = f"{args.case}/{args.subcase} {args.profile} 25351065"
    if scenario:
        print(f"Load only the disposable library for fixture {fixture_identity[0]}. Close voice apps and use only generated audio.")
        print(scenario["matrix_observation"])
        if args.case in ("I-55", "I-57") and args.subcase.startswith("current-"):
            print("Verify the intended fixture category is selected in the UI and contains the expected clips.")
        if effect == "mutation":
            print("Record the fixture's original list, category, selection, routing, mute and volume. Keep local Stop available.")
            print("Set a low audible level before playback. Verify the selected or playing clip is generated audio.")
            phrase = f"mutate {phrase} {fixture_identity[0]}"
    if permit is None:
        require(input(f"Type {phrase} to authorize this single invocation\n> ") == phrase, "operator_declined")
    destination.mkdir()
    record = {"case": args.case, "subcase": args.subcase, "profile": "steam-paid", "steam_app": 629520,
              "steam_build": 25351065, "product": PRODUCT, "rc_prerequisite": RC,
              "soundpad_sha256": STEAM_IMAGE, "process_ref": "unverified",
              "fixture": fixture_identity[0] if fixture_identity else "no-library", "effect": effect,
              "revision": revision, "tree": git("rev-parse", "HEAD^{tree}"),
              "toolchain": args.toolchain, "test_sha256": args.sha256, "selector": selector, "flags": list(FLAGS),
              "started_utc": datetime.now(timezone.utc).isoformat(), "settlement": "unconfirmed"}
    if fixture_identity:
        record["fixture_manifest_sha256"] = fixture_identity[1]
    if permit is not None:
        record["campaign_scope_sha256"] = permit.scope
    child_attempted = False
    with (destination / "started.json").open("x", encoding="utf-8") as stream:
        json.dump(record, stream, indent=2)
        stream.write("\n")
    try:
        record["compiler"] = compiler(args.toolchain)
        record["lockfile_sha256"] = digest(ROOT / "Cargo.lock")
        process = verify_profile()
        identity = f"{process['started']}|{process['pid']}|{STEAM_IMAGE}"
        record["process_ref"] = hashlib.sha256(identity.encode("ascii")).hexdigest()[:16]
        require(git("rev-parse", "HEAD") == revision and not git("status", "--porcelain=v1", "--untracked-files=all"),
                "revision_changed")
        require(digest(binary) == args.sha256, "test_executable_changed")
        env = {key: value for key, value in os.environ.items() if not key.startswith("SOUNDPAD_M8_")}
        env["SOUNDPAD_M8_LAUNCHER"] = "interactive-v1"
        if permit is not None:
            env.update(permit.before_child(process, record))
            env["SOUNDPAD_M8_CAMPAIGN_BASELINE"] = permit.scope
        if verify_profile() != process:
            raise Denied("authorized_process_changed")
        if scenario:
            require(m8_fixtures.verify(args.fixture_root) == fixture_identity, "fixture_changed_before_connect")
            env["SOUNDPAD_M8_FIXTURE_ROOT"] = str(args.fixture_root)
            grant = lambda pid: fixture_grant(*selection, selector, effect, fixture_identity[0], revision,
                                              args.toolchain, pid, int(time.time()) + 30)
        else:
            grant = lambda pid: grant_bytes(*selection, selector, revision, args.toolchain, pid, int(time.time()) + 30)
        if permit is not None:
            permit.available()
        attempted.touch(exist_ok=False)
        child_attempted = True
        result = supervise([str(binary), selector, *FLAGS], grant=grant, env=env)
        record.update(inspect(result, selection, selector))
        if effect == "mutation":
            record["generated_media_unchanged_before_restore"] = False
            require(m8_fixtures.verify(args.fixture_root) == fixture_identity,
                    "fixture_media_changed_before_restore")
            record["generated_media_unchanged_before_restore"] = True
        if record["outcome"] == "passed":
            require(verify_profile() == process, "authorized_process_changed_after")
            if permit is not None:
                permit.complete(record, result)
            elif scenario:
                observed = f"observed {args.case}/{args.subcase}"
                require(input(f"Compare the named setup and effect in Soundpad. Type {observed} to attest\n> ") == observed,
                        "effect_unverified")
                if effect == "mutation":
                    restored = f"restored {fixture_identity[0]}"
                    require(input(f"Restore the listed UI and audio baseline. Type {restored} to attest\n> ") == restored,
                            "restoration_unverified")
                    require(m8_fixtures.verify(args.fixture_root) == fixture_identity, "fixture_restoration_mismatch")
                    record["restoration"] = "operator-attested"
                    record["generated_media_unchanged"] = True
                record["effect_evidence"] = "operator-observed"
    except (Denied, OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError, EOFError, KeyboardInterrupt) as error:
        reason = "launcher_io_or_metadata_error"
        if isinstance(error, Denied):
            reason = str(error)
        if isinstance(error, KeyboardInterrupt):
            reason = "operator_interrupted"
        record["outcome"] = "failed"
        record["followup_failure" if "reason" in record else "reason"] = reason
    if record["outcome"] == "failed" and child_attempted and effect == "mutation":
        record.setdefault("delivery", "possibly-executed")
        record.setdefault("restoration", "unverified")
        print("Stop playback or capture locally now. Check the fixture and restore the original UI and audio state manually.")
        print("Preserve this result for maintainer disposition before starting another case.")
    record["finished_utc"] = datetime.now(timezone.utc).isoformat()
    if record["outcome"] == "failed":
        store_result(failure, record)
    store_result(destination / "result.json", record)
    print(f"M8 {record['outcome']}" if record["outcome"] == "passed" else f"M8 failed {record['reason']}")
    return record["outcome"] == "passed"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--case", required=True)
    parser.add_argument("--subcase", required=True)
    parser.add_argument("--profile", required=True, choices=("steam-paid", "steam-demo", "standalone-paid", "standalone-trial"))
    parser.add_argument("--toolchain", required=True, choices=TOOLCHAINS)
    parser.add_argument("--exe", required=True, type=Path)
    parser.add_argument("--sha256", required=True)
    parser.add_argument("--evidence-directory", required=True, type=Path)
    parser.add_argument("--fixture-root", type=Path)
    parser.add_argument("--mutation", action="store_true")
    try:
        return 0 if launch(parser.parse_args()) else 1
    except Denied as error:
        print(f"M8 denied {error}", file=sys.stderr)
    except (OSError, ValueError, KeyError, subprocess.SubprocessError, EOFError, KeyboardInterrupt):
        print("M8 denied launcher_preparation_error", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
