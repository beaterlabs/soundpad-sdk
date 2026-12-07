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

import m8_campaign as campaign
import m8_live as live
import m8_qualification as qualification


OPTIONS = None
REVISION = "a4ca8056328bd850dac25a0a79a1d36fa823dcd4"


def python_child(code):
    return [sys.executable, "-I", "-c", code]


class QualificationTests(unittest.TestCase):
    def test_exact_inventory_and_full_catalog_accounting(self):
        rows = qualification.inventory()
        self.assertEqual(len(rows), 20)
        self.assertEqual({row["case"] for row in rows if row["effect"] == "mutation"}, {"I-40"})
        self.assertFalse({"I-31", "I-39"} & {row["case"] for row in rows})
        self.assertEqual({row["case"] for row in qualification.coverage()},
                         {f"I-{i:02d}" for i in range(1, 59)})
        self.assertEqual(len(qualification.coverage()), len(live.scenario_catalog()))

    @staticmethod
    def failure():
        return {"outcome": "failed", "reason": "child_failed", "exit_code": 101, "settlement": "confirmed",
                "connect_attempts_observed": 1, "diagnostic_bytes_discarded": 0, "timed_out": False,
                "child_reaped": True, "diagnostics_complete": True, "grant_delivered": True,
                "child_failure_stage": "observation_mismatch"}

    def test_quarantine_requires_matching_evidence_and_read_only(self):
        idle = qualification.row("1.100.1", ("I-19", "idle"))
        failure = {**self.failure(), "child_failure_stage": "query", "unknown_read_value": "GetPlaybackPositionInMs"}
        self.assertTrue(qualification.recoverable(idle, failure))
        for change in ({"unknown_read_value": "GetRecordingPeak"}, {"settlement": "unconfirmed"},
                       {"timed_out": True}, {"followup_failure": "state_changed"}, {"grant_delivered": False}):
            self.assertFalse(qualification.recoverable(idle, {**failure, **change}))
        self.assertFalse(qualification.recoverable(qualification.row("1.100.1", qualification.MUTE),
                                                   self.failure()))

    def test_mute_success_requires_independent_restoration_marker(self):
        permit = qualification.Permit({}, "scope", {}, None, time.monotonic() + 200)
        receipt = {"case": "I-40", "subcase": "campaign-mute-round-trip", "effect": "mutation"}
        fake = argparse.Namespace(output=b"")
        with self.assertRaisesRegex(live.Denied, "qualification_mute_restoration_unverified"):
            permit.complete(receipt, fake)
        self.assertNotIn("restoration", receipt)
        fake.output = b"M8_RESTORATION mute\n"
        permit.complete(receipt, fake)
        self.assertEqual(receipt["restoration"], "sdk-verified-unmuted")

    def test_mute_mismatch_keeps_readback_separate_from_restoration(self):
        output = (
            b"running 1 test\ntest live_fixture_mutation ... M8_CONNECT\n"
            b"M8_MUTE_ACK set\nM8_MEASURE mute_after_set 1\nM8_MEASURE mute_volume_after_set 0\n"
            b"M8_SETTLEMENT confirmed\nM8_DELIVERY possibly-executed\nM8_CASE_FAILED observation_mismatch\n"
        )
        result = live.ChildResult(101, False, True, True, True, 0, 0.01, output)
        receipt = live.inspect(result, qualification.MUTE, "live_fixture_mutation")
        self.assertEqual(receipt["mute_acknowledged_writes"], ["set"])
        self.assertEqual(receipt["measurements"], {"mute_after_set": 1, "mute_volume_after_set": 0})
        self.assertEqual(receipt["outcome"], "failed")
        self.assertNotIn("restoration", receipt)

    def test_post_mute_evidence_is_bound_to_the_unchanged_attempt_and_operator_report(self):
        with tempfile.TemporaryDirectory() as temp:
            original = Path(temp) / "m8-automated-1234"
            source = original.with_name(original.name + "-qualification")
            attempt = source / "attempt-17"
            (attempt / "case").mkdir(parents=True)
            archive = qualification.MUTE_ATTEMPT
            for name in ("approved.json", "summary.json", "first-failure.json"):
                (source / name).write_bytes((archive / name).read_bytes())
            receipt = (archive / "attempt-17.json").read_bytes()
            (attempt / "case/result.json").write_bytes(receipt)
            (attempt / "first-failure.json").write_bytes(receipt)
            doc = json.loads((source / "approved.json").read_bytes())
            self.assertEqual(qualification.post_mute_evidence(doc, original)["unattempted_mutation_on_hold"], 19)
            changed_profile = {**doc, "profile": {**doc["profile"], "process_ref": "different"}}
            with self.assertRaisesRegex(live.Denied, "prior_qualification_identity_changed"):
                qualification.post_mute_evidence(changed_profile, original)
            report = Path(temp) / "operator.json"
            report.write_text("{}", encoding="ascii")
            with patch.object(qualification, "MUTE_CONFIRMATION", report), self.assertRaisesRegex(
                    live.Denied, "operator_confirmation_mismatch"):
                qualification.post_mute_evidence(doc, original)
            (attempt / "case/result.json").write_bytes(b"{}")
            with self.assertRaisesRegex(live.Denied, "prior_qualification_receipt_changed"):
                qualification.post_mute_evidence(doc, original)
            (attempt / "case/result.json").write_bytes(receipt)
            (source / "attempt-19/.active-invocation").mkdir(parents=True)
            with self.assertRaisesRegex(live.Denied, "prior_qualification_held"):
                qualification.post_mute_evidence(doc, original)

    def test_post_mute_permits_only_pending_read_only_audits_and_stops_on_failed_baseline(self):
        for first_pass in (True, False):
            with self.subTest(first_pass=first_pass), tempfile.TemporaryDirectory() as temp:
                fixture = Path(temp) / "fixture"
                rows = qualification.post_mute_inventory()
                self.assertEqual([(r["prior_ordinal"], r["toolchain"], r["effect"], qualification.key(r)) for r in rows],
                                 [(18, "1.100.1", "read-only", qualification.AUDIT),
                                  (20, "1.88.0", "read-only", qualification.AUDIT)])
                doc = {"fixture": {"id": "1234", "namespace_sha256": campaign.fixture_namespace(fixture)},
                       "cases": rows, "post_mute": {}, "artifacts": {t: {"test_sha256": ""} for t in live.TOOLCHAINS},
                       "qualification": {"continuation_receipts_sha256": {},
                                         "audit_by_toolchain": [qualification.row(t, qualification.AUDIT)
                                                                for t in live.TOOLCHAINS]}}

                def launch(args, permit):
                    self.assertFalse(args.mutation)
                    ok = first_pass
                    args.evidence_directory.mkdir()
                    result = {"case": args.case, "subcase": args.subcase, "campaign_scope_sha256": permit.scope,
                              "toolchain": args.toolchain, "effect": "read-only", "selector": "live_fixture_query",
                              "outcome": "passed", "settlement": "confirmed"}
                    if not ok:
                        result.update(self.failure())
                        live.store_result(args.evidence_directory.parent / "first-failure.json", result)
                    live.store_result(args.evidence_directory / "result.json", result)
                    return ok

                with (patch.object(qualification, "preflight", return_value={}),
                      patch.object(qualification, "post_mute_evidence", return_value={}),
                      patch.object(live, "launch", side_effect=launch) as child):
                    expanded = {**doc, "cases": rows + [qualification.row("1.88.0", qualification.MUTE)]}
                    with self.assertRaisesRegex(live.Denied, "qualification_plan_changed"):
                        qualification.run(expanded, {}, fixture, (Path("a"), Path("b")), campaign.scope_digest(expanded))
                    child.assert_not_called()
                    scope = campaign.scope_digest(doc)
                    self.assertEqual(qualification.run(doc, {}, fixture, (Path("a"), Path("b")), scope), first_pass)
                    self.assertEqual(child.call_count, 2 if first_pass else 1)
                    with self.assertRaisesRegex(live.Denied, "qualification_already_reserved"):
                        qualification.run(doc, {}, fixture, (Path("a"), Path("b")), scope)

    def test_restored_observation_inventory_is_read_only_and_scoped(self):
        rows = qualification.observation_inventory()
        self.assertEqual(len(rows), 26)
        for toolchain in live.TOOLCHAINS:
            selected = [qualification.key(item) for item in rows if item["toolchain"] == toolchain]
            self.assertEqual(selected, [qualification.AUDIT, *qualification.FIXTURE_READS, qualification.AUDIT])
        self.assertTrue(all(item["effect"] == "read-only" and item["selector"] == "live_fixture_query" for item in rows))
        coverage = {qualification.key(item): item["disposition"] for item in qualification.coverage(observe=True)}
        self.assertEqual(set(coverage), set(live.scenario_catalog()))
        self.assertEqual({key for key, status in coverage.items() if status == "planned"},
                         {qualification.key(row) for row in rows})
        self.assertIn("unresolved", coverage[qualification.MUTE])
        blocked = {**self.failure(), "child_failure_stage": "no_fixture_category"}
        tree = qualification.row(live.TOOLCHAINS[0], ("I-53", "campaign-category-sounds"))
        entry = qualification.row(live.TOOLCHAINS[0], ("I-54", "campaign-category-sounds"))
        self.assertFalse(qualification.recoverable(tree, blocked))
        self.assertTrue(qualification.recoverable(entry, blocked))
        invalid_xml = {**self.failure(), "child_failure_stage": "query",
                       "read_protocol_failure": {"kind": "InvalidXml", "command": "GetCategories"}}
        self.assertTrue(qualification.recoverable(tree, invalid_xml))
        self.assertFalse(qualification.recoverable(tree, {**invalid_xml, "settlement": "unconfirmed"}))
        invalid_xml["read_protocol_failure"]["command"] = "GetSoundlist"
        self.assertFalse(qualification.recoverable(tree, invalid_xml))

    def test_sparse_category_inventory_and_rejection_are_isolated(self):
        rows = qualification.observation_inventory(sparse=True)
        self.assertEqual(len(rows), 12)
        for toolchain in live.TOOLCHAINS:
            selected = [qualification.key(row) for row in rows if row["toolchain"] == toolchain]
            self.assertEqual(selected, [qualification.AUDIT, *qualification.SPARSE_READS, qualification.AUDIT])
        self.assertTrue(all(row["effect"] == "read-only" and row["selector"] == "live_fixture_query" for row in rows))
        rejection = {**self.failure(), "child_failure_stage": "query",
                     "read_application_failure": {"code": 404, "command": "GetCategory"}}
        self.assertTrue(qualification.recoverable(rows[1], rejection))
        self.assertFalse(qualification.recoverable(rows[1], {**rejection, "settlement": "unconfirmed"}))
        self.assertFalse(qualification.recoverable(rows[1], {**rejection, "read_application_failure": {
            "code": 404, "command": "GetSoundlist"}}))
        named = qualification.row(live.TOOLCHAINS[0], ("I-54", "campaign-category-metadata"))
        self.assertFalse(qualification.recoverable(named, rejection))

    def test_sparse_reference_requires_archived_and_scratch_evidence_to_match(self):
        with tempfile.TemporaryDirectory() as temp:
            original = Path(temp) / "campaign"
            source = original.with_name(original.name + "-qualification-post-i40-observations")
            archive = qualification.OBSERVATIONS
            for name in ("approved.json", "summary.json", "attempt-08.json", "attempt-21.json", "audit-09.json"):
                path = source / name
                if name.startswith(("attempt-", "audit-")):
                    path = source / name.removesuffix(".json") / "case/result.json"
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes((archive / name).read_bytes())
            plan = json.loads((source / "approved.json").read_bytes())
            reference = qualification.sparse_reference(plan, original)
            self.assertEqual(reference["observations_scope_sha256"], qualification.OBSERVATION_SCOPE)
            (source / "attempt-21/case/result.json").write_bytes(b"{}")
            with self.assertRaisesRegex(live.Denied, "prior_observation_receipt_changed"):
                qualification.sparse_reference(plan, original)

    def test_missing_fixture_category_quarantines_family_after_recovery_audit(self):
        for audit_pass in (True, False):
            with self.subTest(audit_pass=audit_pass), tempfile.TemporaryDirectory() as temp:
                fixture = Path(temp) / "fixture"
                rows = qualification.observation_inventory()
                attempts = []
                doc = {"fixture": {"id": "1234", "namespace_sha256": campaign.fixture_namespace(fixture)},
                       "cases": rows, "post_mute": {}, "restored_fixture": {},
                       "artifacts": {t: {"test_sha256": ""} for t in live.TOOLCHAINS},
                       "qualification": {"continuation_receipts_sha256": {},
                                         "audit_by_toolchain": [qualification.row(t, qualification.AUDIT)
                                                                for t in live.TOOLCHAINS]}}

                def launch(args, permit):
                    self.assertFalse(args.mutation)
                    attempts.append((args.case, args.subcase, args.toolchain))
                    failed_category = args.case == "I-54"
                    ok = not failed_category and (audit_pass or not args.evidence_directory.parent.name.startswith("audit-"))
                    result = {"case": args.case, "subcase": args.subcase, "campaign_scope_sha256": permit.scope,
                              "toolchain": args.toolchain, "effect": "read-only", "selector": "live_fixture_query",
                              "outcome": "passed", "settlement": "confirmed"}
                    if not ok:
                        result.update(self.failure())
                        if failed_category:
                            result["child_failure_stage"] = "no_fixture_category"
                        live.store_result(args.evidence_directory.parent / "first-failure.json", result)
                    args.evidence_directory.mkdir()
                    live.store_result(args.evidence_directory / "result.json", result)
                    return ok

                with (patch.object(qualification, "preflight", return_value={}),
                      patch.object(qualification, "post_mute_evidence", return_value={}),
                      patch.object(qualification, "restored_evidence", return_value={}),
                      patch.object(live, "launch", side_effect=launch)):
                    scope = campaign.scope_digest(doc)
                    self.assertEqual(qualification.run(doc, {}, fixture, (Path("a"), Path("b")), scope), audit_pass)
                self.assertEqual([x for x in attempts if x[0] == "I-54"],
                                 [("I-54", "campaign-category-metadata", "1.100.1")])
                self.assertEqual(any(x[2] == "1.88.0" for x in attempts), audit_pass)
                summary_path = Path(temp) / "m8-automated-1234-qualification-post-i40-observations/summary.json"
                summary = json.loads(summary_path.read_bytes())
                self.assertEqual(sum(x["outcome"] == "quarantined" for x in summary["results"]), 7 if audit_pass else 0)

    def test_observation_retains_numeric_shape_and_redacts_text(self):
        title = ("I-26", "campaign-title-observation")
        output = (b"running 1 test\ntest live_fixture_query ... M8_CONNECT\n"
                  b"M8_MEASURE title_length 8\nM8_MEASURE title_fixture_marker 0\n"
                  b"M8_MEASURE title_product_marker 1\nM8_TITLE private text\n"
                  b"M8_SETTLEMENT confirmed\nM8_FIXTURE_RESULT I-26 campaign-title-observation\n"
                  b"test result: ok. 1 passed; 0 failed; 0 ignored;\n")
        child = live.ChildResult(0, False, True, True, True, 0, 0.01, output)
        record = live.inspect(child, title, "live_fixture_query")
        self.assertNotIn("private", json.dumps(record))
        permit = qualification.Permit({}, "scope", {}, None, time.monotonic() + 200)
        record.update(case=title[0], subcase=title[1], effect="read-only")
        permit.complete(record, child)
        record["measurements"]["title_fixture_marker"] = 2
        with self.assertRaisesRegex(live.Denied, "observation_evidence_missing"):
            permit.complete(record, child)

    def test_live_dispatch_rechecks_baseline_and_quarantines_dependents(self):
        for audit_pass in (True, False):
            with self.subTest(audit_pass=audit_pass), tempfile.TemporaryDirectory() as temp:
                fixture = Path(temp) / "fixture"
                attempts = []
                doc = {"fixture": {"id": "1234", "namespace_sha256": campaign.fixture_namespace(fixture)},
                       "cases": qualification.inventory(), "artifacts": {t: {"test_sha256": ""} for t in live.TOOLCHAINS},
                       "qualification": {"continuation_receipts_sha256": {},
                                         "audit_by_toolchain": [qualification.row(t, qualification.AUDIT)
                                                                 for t in live.TOOLCHAINS]}}
                scope = campaign.scope_digest(doc)

                def launch(args, permit):
                    attempts.append((args.case, args.subcase, args.toolchain))
                    failure = (args.subcase == "unmuted-baseline"
                               or (args.evidence_directory.parent.name.startswith("audit-") and not audit_pass))
                    args.evidence_directory.mkdir()
                    receipt = {"case": args.case, "subcase": args.subcase, "campaign_scope_sha256": scope,
                               "toolchain": args.toolchain, "effect": "mutation" if args.mutation else "read-only",
                               "selector": "live_fixture_mutation" if args.mutation else "live_fixture_query",
                               "outcome": "passed", "settlement": "confirmed"}
                    if failure:
                        receipt.update(self.failure())
                        live.store_result(args.evidence_directory.parent / "first-failure.json", receipt)
                    live.store_result(args.evidence_directory / "result.json", receipt)
                    return not failure

                with patch.object(qualification, "preflight", return_value={}), patch.object(live, "launch", launch):
                    self.assertEqual(qualification.run(doc, {}, fixture, (Path("a"), Path("b")), scope), audit_pass)
                failed_index = attempts.index(("I-38", "unmuted-baseline", "1.100.1"))
                self.assertEqual(attempts[failed_index + 1][:2], qualification.AUDIT)
                self.assertEqual(any(item[0] == "I-19" for item in attempts), audit_pass)
                self.assertFalse(any(item[0] == "I-40" for item in attempts))
                root = Path(temp) / "m8-automated-1234-qualification"
                first = json.loads((root / "first-failure.json").read_bytes())
                self.assertEqual(first["case"], "I-38")


class CampaignTests(unittest.TestCase):
    def test_campaign_exact_inventory_and_only_reversible_mutation(self):
        rows = campaign.inventory()
        self.assertEqual(len(rows), 26)
        for toolchain in live.TOOLCHAINS:
            selected = [row for row in rows if row["toolchain"] == toolchain]
            self.assertEqual(selected[0]["subcase"], "campaign-baseline")
            self.assertEqual(selected[-1]["subcase"], "campaign-baseline")
            self.assertEqual([(row["case"], row["subcase"]) for row in selected
                              if row["effect"] == "mutation"], [("I-39", "campaign-restore-mid")])
        self.assertNotIn("I-31", {row["case"] for row in rows})

    def test_approval_is_scope_bound_and_first_failure_stops_the_campaign(self):
        with tempfile.TemporaryDirectory() as temporary:
            parent = Path(temporary)
            fixture = parent / "fixture"
            document = {"fixture": {"id": "0000", "namespace_sha256": campaign.fixture_namespace(fixture)},
                        "cases": campaign.inventory(),
                        "artifacts": {v: {"test_sha256": v} for v in live.TOOLCHAINS}}
            approval = campaign.scope_digest(document)
            changed = {**document, "limits": {"seconds": 1}}
            with patch.object(live, "launch", side_effect=[True, False]) as launch:
                with self.assertRaisesRegex(live.Denied, "campaign_approval_scope_mismatch"):
                    campaign.run(changed, {}, fixture, live.TOOLCHAINS, approval)
                with self.assertRaisesRegex(live.Denied, "campaign_evidence_namespace_changed"):
                    campaign.run(document, {}, parent / "copied" / "fixture", live.TOOLCHAINS, approval)
                self.assertFalse(list(parent.iterdir()))
                self.assertFalse(campaign.run(document, {}, fixture, live.TOOLCHAINS, approval))
                self.assertEqual(launch.call_count, 2)
                self.assertEqual(launch.call_args_list[0].args[0].subcase, "campaign-baseline")
                with self.assertRaisesRegex(live.Denied, "campaign_root_already_reserved"):
                    campaign.run(document, {}, fixture, live.TOOLCHAINS, approval)
            summary = json.loads((parent / "m8-automated-0000" / "summary.json").read_text())
            self.assertEqual((summary["completed"], summary["reason"]), (1, "case_failed"))

    def test_permit_rejects_wrong_order_changed_process_stop_and_missing_restoration(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            row = campaign.inventory()[0]
            document = {"cases": [row], "revision": REVISION, "fixture": {"id": "f", "manifest_sha256": "m"}}
            permit = campaign.Permit(document, "scope", {"pid": 7}, directory, time.monotonic() + 200)
            args = argparse.Namespace(toolchain=row["toolchain"], case=row["case"], subcase=row["subcase"],
                                      mutation=False, profile="steam-paid")
            permit.check(args, row["selector"], True, ("f", "m"), REVISION)
            with self.assertRaisesRegex(live.Denied, "campaign_case_differs_from_approval"):
                permit.check(args, "incorrect", True, ("f", "m"), REVISION)
            with self.assertRaisesRegex(live.Denied, "campaign_process_changed"):
                permit.before_child({"pid": 8}, {})
            result = live.ChildResult(0, False, True, True, True, 0, 0.01, b"arbitrary stdout")
            with self.assertRaisesRegex(live.Denied, "campaign_restore_evidence_missing"):
                permit.complete({"case": "I-39", "subcase": "campaign-restore-mid", "effect": "mutation"}, result)
            (directory / "STOP").touch()
            with self.assertRaisesRegex(live.Denied, "campaign_stop_requested"):
                permit.available()

    def test_volume_mutation_uses_durable_prior_value_from_the_same_scope(self):
        with tempfile.TemporaryDirectory() as temporary:
            directory = Path(temporary)
            row = next(row for row in campaign.inventory() if row["effect"] == "mutation")
            toolchain = row["toolchain"]
            document = {"artifacts": {toolchain: {"test_sha256": "test", "rustc_sha256": "rustc"}},
                        "tree": "tree", "lockfile_sha256": "lock"}
            permit = campaign.Permit(document, "scope", {"pid": 7}, directory, time.monotonic() + 200)
            permit.completed = row["ordinal"] - 1
            receipt = directory / f"case-{permit.completed:02d}"
            receipt.mkdir()
            record = {"toolchain": toolchain, "effect": "mutation", "test_sha256": "test",
                      "compiler": {"rustc_sha256": "rustc"}, "tree": "tree", "lockfile_sha256": "lock"}
            result = {"case": "I-37", "subcase": "campaign-volume-baseline", "outcome": "passed",
                      "settlement": "confirmed", "campaign_scope_sha256": "different", "toolchain": toolchain,
                      "measurements": {"volume_before": 23}}
            path = receipt / "result.json"
            path.write_text(json.dumps(result), encoding="utf-8")
            with self.assertRaisesRegex(live.Denied, "campaign_volume_baseline_unavailable"):
                permit.before_child({"pid": 7}, record)
            result["campaign_scope_sha256"] = "scope"
            path.write_text(json.dumps(result), encoding="utf-8")
            self.assertEqual(permit.before_child({"pid": 7}, record), {"SOUNDPAD_M8_EXPECTED_VOLUME": "23"})
            self.assertEqual(record["previous_volume"], 23)

    def test_interactive_launcher_cannot_start_campaign_only_cases(self):
        args = argparse.Namespace(case="I-39", subcase="campaign-restore-mid")
        with patch.dict(live.os.environ, {}, clear=True), patch.object(live.sys, "platform", "win32"), \
             patch.object(live.sys, "getwindowsversion", return_value=argparse.Namespace(build=22631), create=True), \
             patch.object(live.sys.stdin, "isatty", return_value=True), patch.object(live, "supervise") as child:
            with self.assertRaisesRegex(live.Denied, "campaign_permit_required"):
                live.launch(args)
            child.assert_not_called()

    def test_continuation_covers_only_the_eligible_tail_and_a_new_volume_preflight(self):
        cases = campaign.continuation_inventory()
        self.assertEqual([row["ordinal"] for row in cases], list(range(1, 15)))
        self.assertEqual([row["prior_ordinal"] for row in cases], [None, *range(13, 25), 26])
        self.assertTrue(all(row["effect"] == "read-only" for row in cases))
        self.assertEqual(cases[0]["subcase"], "campaign-volume-baseline")
        self.assertEqual(cases[1]["toolchain"], "1.100.1")
        self.assertEqual({row["toolchain"] for row in cases[2:]}, {"1.88.0"})
        self.assertFalse({"I-31", "I-39"} & {row["case"] for row in cases})

    def test_continuation_rejects_changed_prior_evidence_and_preserves_the_failure(self):
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Path(temporary) / "fixture"
            archived = json.loads((campaign.I39_CAMPAIGN / "approved.json").read_bytes())
            identity = archived["fixture"]
            original = campaign.original_root(fixture, identity["id"])
            original.mkdir()
            for name in ("approved.json", "summary.json", "first-failure.json"):
                (original / name).write_bytes((campaign.I39_CAMPAIGN / name).read_bytes())
            with patch.object(campaign, "fixture_namespace", return_value=identity["namespace_sha256"]):
                disposition = campaign.continuation_evidence(fixture, identity["id"], identity["manifest_sha256"])
                self.assertEqual(disposition["reported_volume_percent"], 100)
                document = {"fixture": identity, "cases": campaign.continuation_inventory(),
                            "artifacts": {v: {"test_sha256": v} for v in live.TOOLCHAINS},
                            "continuation": disposition}
                wrong = {**document, "cases": campaign.inventory()}
                with patch.object(live, "launch", side_effect=[True, False]) as launch:
                    with self.assertRaisesRegex(live.Denied, "campaign_approval_scope_mismatch"):
                        campaign.run(document, {}, fixture, live.TOOLCHAINS, campaign.I39_SCOPE)
                    with self.assertRaisesRegex(live.Denied, "continuation_inventory_changed"):
                        campaign.run(wrong, {}, fixture, live.TOOLCHAINS, campaign.scope_digest(wrong))
                    self.assertFalse(campaign.run(document, {}, fixture, live.TOOLCHAINS,
                                                  campaign.scope_digest(document)))
                    self.assertEqual(launch.call_count, 2)
                kept = original / "first-failure.json"
                self.assertEqual(kept.read_bytes(), (campaign.I39_CAMPAIGN / kept.name).read_bytes())
                kept.write_text("{}")
                with self.assertRaisesRegex(live.Denied, "prior_campaign_record_changed"):
                    campaign.continuation_evidence(fixture, identity["id"], identity["manifest_sha256"])

    def test_continuation_preflight_requires_exact_reported_volume(self):
        document = {"continuation": {"reported_volume_percent": 100}}
        permit = campaign.Permit(document, "scope", {}, None, time.monotonic() + 200)
        record = {"case": "I-37", "subcase": "campaign-volume-baseline", "effect": "read-only",
                  "measurements": {"volume_before": 99}}
        with self.assertRaisesRegex(live.Denied, "campaign_manual_restoration_mismatch"):
            permit.complete(record, None)
        self.assertNotIn("effect_evidence", record)
        record["measurements"]["volume_before"] = 100
        permit.complete(record, None)
        self.assertEqual(record["effect_evidence"], "sdk-assertions-verified")
        self.assertNotIn("restoration", record)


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

    def test_volume_mismatch_retains_acknowledgment_without_crediting_restoration(self):
        output = (
            b"running 1 test\ntest live_fixture_mutation ... M8_CONNECT\n"
            b"M8_VOLUME_ACK set\nM8_MEASURE volume_after_set 42\n"
            b"M8_SETTLEMENT confirmed\nM8_DELIVERY possibly-executed\n"
            b"M8_CASE_FAILED observation_mismatch\n"
        )
        result = live.ChildResult(101, False, True, True, True, 0, 0.01, output)
        record = live.inspect(result, ("I-39", "campaign-restore-mid"), "live_fixture_mutation")
        self.assertEqual(record["volume_acknowledged_writes"], ["set"])
        self.assertEqual(record["measurements"], {"volume_after_set": 42})
        self.assertEqual(record["outcome"], "failed")
        self.assertEqual(record["delivery"], "possibly-executed")
        self.assertNotIn("restoration", record)

    def test_append_failure_retains_typed_per_request_error_and_separate_case_delivery(self):
        output = (
            b"running 1 test\ntest live_fixture_mutation ... M8_CONNECT\n"
            b"M8_SETTLEMENT confirmed\n"
            b"M8_APPEND_ERROR post-append-read|GetSoundlist|Queue|NotSent|QueueFull|0|0\n"
            b"M8_DELIVERY possibly-executed\nM8_CASE_FAILED query\n"
        )
        result = live.ChildResult(101, False, True, True, True, 0, 0.01, output)
        record = live.inspect(result, ("I-31", "unicode-path"), "live_fixture_mutation")
        self.assertEqual(record["sdk_error"], {
            "step": "post-append-read", "command": "GetSoundlist", "stage": "Queue",
            "delivery": "NotSent", "kind": "QueueFull", "application_code": None, "win32_code": None,
        })
        self.assertEqual(record["delivery"], "possibly-executed")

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
