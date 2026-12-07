"""Synthetic launcher tests. Optional binaries are exercised only on denied paths."""
import argparse
import csv
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

import m8_live as live


OPTIONS = None
REVISION = "a4ca8056328bd850dac25a0a79a1d36fa823dcd4"


def python_child(code):
    return [sys.executable, "-I", "-c", code]


class SupervisorTests(unittest.TestCase):
    def test_redirected_grant_eof_and_output_limit(self):
        result = live.supervise(python_child("import sys; print(sys.stdin.read()); sys.stdout.write('x' * 65536)"),
                                grant=lambda _: b"synthetic\n")
        self.assertEqual(result.exit_code, 0)
        self.assertTrue(result.grant_delivered and result.output_complete and result.reaped)
        self.assertEqual(len(result.output), live.CAPTURE)
        self.assertGreater(result.dropped_bytes, 0)
        self.assertTrue(result.output.startswith(b"synthetic"))

    def test_timeout_reaps_only_the_supervised_child(self):
        sibling = subprocess.Popen(python_child("import time; time.sleep(10)"),
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            result = live.supervise(python_child("import time; time.sleep(10)"), timeout=0.2, reap_budget=1)
            self.assertTrue(result.timed_out and result.reaped)
            self.assertIsNone(sibling.poll())
        finally:
            self.assertTrue(live.stop_child(sibling, time.monotonic() + 1))

    def test_inherited_output_hold_has_bounded_cleanup(self):
        result = live.supervise(python_child(
            "import subprocess, sys; subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(2)'])"
        ), timeout=0.8, reap_budget=0.15)
        self.assertTrue(result.reaped and not result.timed_out)
        self.assertFalse(result.output_complete)
        self.assertLess(result.elapsed_seconds, 0.8)

    def test_reap_and_zero_test_exit_are_not_settlement(self):
        output = b"running 0 tests\nM8_CONNECT\nprivate C:/Users/sample/sound-list.wav\n"
        result = live.ChildResult(0, False, True, True, True, 0, 0.01, output)
        record = live.inspect(result, ("I-41", "responsive"), "live_responsive_ping")
        self.assertEqual(record["settlement"], "unconfirmed")
        self.assertEqual(record["reason"], "libtest_selection_or_result_missing")
        self.assertNotIn("sound-list", json.dumps(record))
        result.output += b"M8_SETTLEMENT confirmed\n"
        self.assertEqual(live.inspect(result, ("I-41", "responsive"), "live_responsive_ping")["settlement"], "unconfirmed")
        result.output = b"running 1 test\ntest incorrect_selector ... M8_CONNECT\nM8_SETTLEMENT confirmed\n"
        self.assertEqual(live.inspect(result, ("I-41", "responsive"), "live_responsive_ping")["settlement"], "unconfirmed")
        result.output = result.output.replace(b"incorrect_selector", b"live_responsive_ping")
        result.exit_code = 1
        self.assertEqual(live.inspect(result, ("I-41", "responsive"), "live_responsive_ping")["settlement"], "confirmed")
        result.timed_out = True
        self.assertEqual(live.inspect(result, ("I-41", "responsive"), "live_responsive_ping")["settlement"], "unconfirmed")

    def test_fixture_mismatch_retains_the_count_and_confirmed_settlement(self):
        output = (
            b"running 1 test\ntest live_fixture_query ... M8_CONNECT\n"
            b"M8_MEASURE sound_count 2\nM8_SETTLEMENT confirmed\n"
            b"M8_CASE_FAILED observation_mismatch\nprivate fixture data\n"
        )
        result = live.ChildResult(101, False, True, True, True, 0, 0.01, output)
        record = live.inspect(result, ("I-23", "normal"), "live_fixture_query")
        self.assertEqual(record["measurements"], {"sound_count": 2})
        self.assertEqual(record["child_failure_stage"], "observation_mismatch")
        self.assertEqual(record["settlement"], "confirmed")
        self.assertEqual(record["outcome"], "failed")
        self.assertNotIn("private fixture data", json.dumps(record))

    def test_record_keeps_first_failure_and_never_retries(self):
        with tempfile.TemporaryDirectory() as temporary:
            tmp = Path(temporary)
            exe = tmp / "fixture.exe"
            exe.write_bytes(b"synthetic executable")
            args = argparse.Namespace(case="I-41", subcase="responsive", profile="steam-paid", toolchain="1.100.1",
                                      exe=exe, sha256=live.digest(exe), evidence_directory=tmp / "evidence")
            result = live.ChildResult(1, False, True, True, True, 0, 0.01,
                                      b"M8_CONNECT\nM8_CASE_FAILED shutdown\nprivate library title\n")
            def fake_git(action, *arguments):
                if action == "status":
                    return ""
                return REVISION
            with patch.dict(live.os.environ, {}, clear=True), patch("sys.platform", "win32"), \
                 patch.object(live.sys, "getwindowsversion", return_value=argparse.Namespace(build=26200), create=True), \
                 patch.object(live.sys.stdin, "isatty", return_value=True), patch("builtins.input", return_value="I-41/responsive steam-paid 25351065"), \
                 patch.object(live, "git", side_effect=fake_git), patch.object(live, "compiler", return_value={}), \
                 patch.object(live, "verify_profile", return_value={"pid": 1, "started": "synthetic"}), \
                 patch.object(live, "supervise", return_value=result) as supervisor:
                self.assertFalse(live.launch(args))
                args.evidence_directory = tmp / "another"
                with self.assertRaisesRegex(live.Denied, "prior_failure_requires_disposition"):
                    live.launch(args)
                supervisor.assert_called_once()
            report = (tmp / "evidence" / "result.json").read_text(encoding="utf-8")
            self.assertEqual((tmp / "first-failure.json").read_text(encoding="utf-8"), report)
            self.assertEqual(json.loads(report)["child_failure_stage"], "shutdown")
            self.assertNotIn("private library", report)

    def test_mutation_timeout_is_uncertain_and_unsettled(self):
        result = live.ChildResult(1, True, True, False, True, 0, 60, b"M8_CONNECT\n")
        record = live.inspect(result, ("I-39", "mid"), "live_fixture_mutation")
        self.assertEqual(record["delivery"], "possibly-executed")
        self.assertEqual(record["settlement"], "unconfirmed")

    def test_campaign_retains_hold_if_result_cannot_be_written_after_attempt(self):
        with tempfile.TemporaryDirectory() as temporary:
            parent = Path(temporary)
            with self.assertRaises(OSError):
                with live.campaign(parent) as (_, attempted):
                    attempted.touch()
                    raise OSError("synthetic result write failure")
            with self.assertRaisesRegex(live.Denied, "campaign_invocation_active"):
                with live.campaign(parent):
                    self.fail("unexpected second invocation")

    def test_ci_and_redirected_parent_reject_before_profile(self):
        with patch.dict(live.os.environ, {"CI": "false"}, clear=True), patch.object(live, "verify_profile") as probe:
            with self.assertRaisesRegex(live.Denied, "ci_denied"):
                live.launch(None)
            probe.assert_not_called()
        with patch.dict(live.os.environ, {}, clear=True), patch.object(live.sys.stdin, "isatty", return_value=False), \
             patch.object(live, "verify_profile") as probe:
            with self.assertRaisesRegex(live.Denied, "interactive_terminal_required"):
                live.launch(None)
            probe.assert_not_called()


class CoverageTests(unittest.TestCase):
    def test_ledger_matches_every_form_and_profile(self):
        rows = [line.strip("|").split("|") for line in (live.ROOT / "docs/API_COVERAGE.md").read_text(encoding="utf-8").splitlines()
                if line.startswith("| RC-")]
        with (live.ROOT / "tests/fixtures/m8-coverage.csv").open(newline="", encoding="utf-8") as stream:
            entries = list(csv.DictReader(stream))
        self.assertEqual(len(rows), 58)
        self.assertEqual(len(entries), 232)
        profiles = ("steam-paid", "standalone-paid", "standalone-trial", "steam-demo")
        seen = {(e["case"], e["profile"]): e for e in entries}
        enabled = set()
        for index, row in enumerate(rows, 1):
            case = f"I-{index:02d}"
            self.assertEqual(row[0].strip(), f"RC-{index:02d}")
            for profile in profiles:
                e = seen[(case, profile)]
                self.assertEqual(e["minimum_rc"], row[1].strip())
                self.assertEqual(e["effect"], {"M": "mutation", "Q": "read-only"}[row[6].strip()])
                if profile == "standalone-trial":
                    self.assertEqual(e["vendor_trial_rule"], {"F": "documented-denial", "P": "usage-limit", "U": "unknown"}[row[7].strip()])
                if e["harness_status"] == "enabled":
                    self.assertEqual((profile, e["effect"], e["evidence_status"]), ("steam-paid", "read-only", "m8.2-subcase-observed"))
                    enabled.add((case, e["launch_subcase"]))
                elif e["harness_status"] == "fixture-case":
                    self.assertEqual((profile, e["evidence_status"]), ("steam-paid", "pending"))
                    scenario = live.scenario_catalog()[(case, e["launch_subcase"])]
                    self.assertEqual(scenario["effect"], e["effect"])
                    self.assertEqual(scenario["setup"], "fixture")
                else:
                    self.assertFalse(e["launch_subcase"])
                    self.assertIn(e["evidence_status"], ("pending", "blocked-profile"))
                    if profile != "steam-paid":
                        self.assertEqual(e["harness_status"], "blocked-profile")
        self.assertEqual(enabled, {key for key in live.CASE_SELECTORS if key[0].startswith("I-")})
        self.assertEqual({key[0] for key in live.scenario_catalog()}, {f"I-{i:02d}" for i in range(1, 59)})

    def test_dedicated_oracles_are_held_and_category_routes_are_explicit(self):
        catalog = live.scenario_catalog()
        for selection in [("I-33", "disk-confirmation"), ("I-36", "saved"), ("I-36", "unsaved"),
                          ("I-47", "bounded-speakers"), ("I-48", "bounded-microphone"), ("I-44", "previously-played")]:
            self.assertTrue(catalog[selection]["setup"].startswith("requires-"))
        for form in ("I-55", "I-57"):
            for category in ("explicit", "current"):
                for route in ("speakers", "microphone", "both"):
                    self.assertEqual(catalog[(form, f"{category}-{route}")]["effect"], "mutation")

    def test_generated_fixture_rejects_changed_media(self):
        with tempfile.TemporaryDirectory() as temporary:
            fixture = live.m8_fixtures.prepare(Path(temporary))
            identity, total = live.m8_fixtures.verify(fixture)
            self.assertEqual(fixture.name, f"m8-fixture-{identity}")
            self.assertEqual(len(total), 64)
            (fixture / "01-anchor.wav").write_bytes(b"replacement")
            with self.assertRaises(ValueError):
                live.m8_fixtures.verify(fixture)


class EntryPointDenials(unittest.TestCase):
    def test_integration_and_legacy_subprocesses(self):
        if not OPTIONS.integration:
            self.skipTest("pass synthetic build executable paths to exercise the real entry points")
        env = {key: value for key, value in live.os.environ.items() if key not in live.CI_NAMES}
        env["SOUNDPAD_M8_LAUNCHER"] = "interactive-v1"
        for executable, identity in [
            (OPTIONS.integration, "live_gate::tests::live_gate_synthetic_build_identity"),
            (OPTIONS.legacy, "test_support::live_gate::tests::live_gate_synthetic_build_identity"),
        ]:
            child = live.supervise([str(executable), identity, "--exact", "--nocapture"], timeout=6)
            self.assertTrue(child.reaped and child.output_complete and child.exit_code == 0)
            self.assertTrue(b"M8_SYNTHETIC_ONLY connector_disabled" in child.output,
                            "refusing to exercise a binary without the synthetic interlock")
        for (case, subcase), selector in live.CASE_SELECTORS.items():
            executable = OPTIONS.integration if case.startswith("I-") else OPTIONS.legacy
            def valid(pid):
                return live.grant_bytes(case, subcase, selector, REVISION, OPTIONS.toolchain, pid, int(time.time()) + 30)
            wrong_profile = lambda pid: valid(pid).replace(b"|steam-paid|", b"|standalone-trial|")
            incomplete = lambda pid: valid(pid)[:-1]
            malformed = lambda _: b"bad-record\n"
            prefix = "live_" if case.startswith("I-") else "live_tier2_"
            broad = (str(executable), prefix, "--ignored", "--nocapture", "--test-threads=1")
            exact = (str(executable), selector, *live.FLAGS)
            for command, grant, child_env, expected in [
                (broad, valid, env, b"exact_selection_required"),
                (exact, None, {**env, "CI": "false"}, b"ci_denied"),
                (exact, None, env, b"malformed_grant"),
                (exact, incomplete, env, b"malformed_grant"),
                (exact, malformed, env, b"grant_does_not_match_selection_or_profile"),
                (exact, wrong_profile, env, b"grant_does_not_match_selection_or_profile"),
                (exact, valid, env, b"synthetic_connector_disabled"),
            ]:
                with self.subTest(selector=selector, denial=expected):
                    child = live.supervise(command, grant=grant, env=child_env, timeout=6)
                    self.assertTrue(child.reaped and child.output_complete and not child.timed_out)
                    self.assertNotEqual(child.exit_code, 0)
                    self.assertTrue(b"M8_GATE_DENIED " + expected in child.output, "expected typed gate denial")
                    self.assertFalse(b"M8_CONNECT" in child.output, "live connector marker reached")
        for case, subcase, effect, selector in [
            ("I-23", "normal", "read-only", "live_fixture_query"),
            ("I-31", "unicode-path", "mutation", "live_fixture_mutation"),
        ]:
            def receipt(pid):
                return live.fixture_grant(case, subcase, selector, effect, "0123456789abcdef", REVISION,
                                          OPTIONS.toolchain, pid, int(time.time()) + 30)
            for command, grant, expected in [
                ((str(OPTIONS.integration), "live_fixture_", "--ignored", "--nocapture", "--test-threads=1"),
                 receipt, b"exact_selection_required"),
                ((str(OPTIONS.integration), selector, *live.FLAGS),
                 lambda pid: receipt(pid).replace(b"|steam-paid|", b"|steam-demo|"), b"grant_does_not_match_selection_or_profile"),
                ((str(OPTIONS.integration), selector, *live.FLAGS), receipt, b"synthetic_connector_disabled"),
            ]:
                child = live.supervise(command, grant=grant, env=env, timeout=6)
                self.assertTrue(child.reaped and child.output_complete and not child.timed_out)
                self.assertNotEqual(child.exit_code, 0)
                self.assertTrue(b"M8_GATE_DENIED " + expected in child.output, "expected fixture gate denial")
                self.assertFalse(b"M8_CONNECT" in child.output, "live connector marker reached")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--integration", type=Path)
    parser.add_argument("--legacy", type=Path)
    parser.add_argument("--toolchain", choices=live.TOOLCHAINS)
    OPTIONS = parser.parse_args()
    if any((OPTIONS.integration, OPTIONS.legacy, OPTIONS.toolchain)) and not all((OPTIONS.integration, OPTIONS.legacy, OPTIONS.toolchain)):
        parser.error("provide both synthetic test executables and their toolchain")
    unittest.main(argv=[sys.argv[0]])
