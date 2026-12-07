"""Plan or run one approved, bounded Steam paid campaign on a loaded fixture."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

import m8_fixtures
import m8_live as live


LIMIT = 25 * 60
PRIOR = live.ROOT / "docs/reviews/evidence/m8/m8-retry-e59c9f2"
DISPOSITION = live.ROOT / "docs/reviews/evidence/m8/m8-i31-disposition.json"
I39_CAMPAIGN = live.ROOT / "docs/reviews/evidence/m8/m8-campaign-7405403"
I39_RESTORATION = live.ROOT / "docs/reviews/evidence/m8/m8-i39-restoration.json"
I39_SCOPE = "839bae8c7767f8d405801144acfcbe75a6d8bc37e7bd338a0e941f1c5f9432ce"
CASE_ORDER = (
    ("I-23", "campaign-baseline"),
    ("I-29", "product-version"),
    ("I-30", "remote-control-version"),
    ("I-41", "responsive"),
    ("I-58", "trial-status"),
    ("I-23", "normal"),
    ("I-24", "from-two"),
    ("I-25", "two-through-three"),
    ("I-25", "singleton"),
    ("I-28", "stopped"),
    ("I-37", "campaign-volume-baseline"),
    ("I-39", "campaign-restore-mid"),
    ("I-23", "campaign-baseline"),
)


def scope_digest(document):
    return hashlib.sha256(json.dumps(document, sort_keys=True, separators=(",", ":"),
                                     ensure_ascii=True).encode("ascii")).hexdigest()


def process_ref(process):
    token = f"{process['started']}|{process['pid']}|{live.STEAM_IMAGE}"
    return hashlib.sha256(token.encode("ascii")).hexdigest()[:16]


def fixture_namespace(fixture):
    # Bind the one-shot evidence root to this canonical fixture location
    # without serializing a user-local path in the approval record.
    return hashlib.sha256(os.fsencode(os.path.normcase(fixture.resolve()))).hexdigest()


def prior_failure():
    name = "case-005-add-unicode.json"
    raw = (PRIOR / name).read_bytes().replace(b"\r\n", b"\n")
    value = hashlib.sha256(raw).hexdigest()
    live.require(f"{value}  {name}" in (PRIOR / "SHA256SUMS").read_text(encoding="utf-8").splitlines(),
                 "prior_failure_digest_mismatch")
    record = json.loads(raw)
    live.require((record["case"], record["outcome"], record["delivery"]) ==
                 ("I-31", "failed", "possibly-executed"), "prior_failure_record_mismatch")
    raw_disposition = DISPOSITION.read_bytes().replace(b"\r\n", b"\n")
    disposition = json.loads(raw_disposition)
    live.require(disposition == {"first_failure_sha256": value, "unicode_clip_present": False,
                                 "manual_changes": False, "restoration": False},
                 "prior_failure_disposition_mismatch")
    return value, hashlib.sha256(raw_disposition).hexdigest(), record["fixture"], record["fixture_manifest_sha256"]


def inventory():
    catalog = live.scenario_catalog()
    rows = []
    for toolchain in live.TOOLCHAINS:
        for case, subcase in CASE_ORDER:
            entry = catalog[case, subcase]
            selector = live.CASE_SELECTORS.get((case, subcase))
            effect = entry["effect"]
            if selector is None:
                live.require(entry["setup"] == "fixture", "campaign_case_not_enabled")
                selector = "live_fixture_query" if effect == "read-only" else "live_fixture_mutation"
            live.require(effect == "read-only" or (case, subcase) == ("I-39", "campaign-restore-mid"),
                         "campaign_mutation_not_enabled")
            rows.append({"ordinal": len(rows) + 1, "toolchain": toolchain, "case": case,
                         "subcase": subcase, "selector": selector, "effect": effect,
                         "observation": entry["matrix_observation"]})
    return rows


def original_root(fixture, fixture_id):
    return fixture.parent / f"m8-automated-{fixture_id}"


def continuation_evidence(fixture, fixture_id, manifest):
    source = original_root(fixture, fixture_id)
    live.require(not (source / ".active-invocation").exists(), "prior_campaign_still_active")
    live.require(not (source / "STOP").exists(), "prior_campaign_stop_requested")
    manifest_lines = (I39_CAMPAIGN / "SHA256SUMS").read_text(encoding="ascii").splitlines()
    anchors = {}
    records = {}
    for name in ("approved.json", "summary.json", "first-failure.json"):
        archived = (I39_CAMPAIGN / name).read_bytes().replace(b"\r\n", b"\n")
        live.require((source / name).read_bytes().replace(b"\r\n", b"\n") == archived,
                     "prior_campaign_record_changed")
        anchors[name] = hashlib.sha256(archived).hexdigest()
        live.require(f"{anchors[name]}  {name}" in manifest_lines, "prior_campaign_archive_digest_mismatch")
        records[name] = json.loads(archived)
    original = records["approved.json"]
    prior_scope = original.pop("scope_sha256")
    live.require(prior_scope == I39_SCOPE == scope_digest(original)
                 and original["cases"] == inventory()
                 and original["fixture"]["id"] == fixture_id
                 and original["fixture"]["manifest_sha256"] == manifest
                 and original["fixture"]["namespace_sha256"] == fixture_namespace(fixture),
                 "prior_campaign_scope_mismatch")
    live.require(records["summary.json"] ==
                 {"scope_sha256": I39_SCOPE, "completed": 11, "planned": 26, "reason": "case_failed"},
                 "prior_campaign_summary_mismatch")
    failure = records["first-failure.json"]
    live.require((failure["campaign_scope_sha256"], failure["case"], failure["subcase"],
                  failure["outcome"], failure["restoration"], failure["previous_volume"]) ==
                 (I39_SCOPE, "I-39", "campaign-restore-mid", "failed", "unverified", 100),
                 "prior_volume_failure_mismatch")
    raw = I39_RESTORATION.read_bytes().replace(b"\r\n", b"\n")
    manual = json.loads(raw)
    live.require(manual == {"first_failure_sha256": anchors["first-failure.json"],
                            "source": "maintainer-ui-report", "manual_steps_percent": [37, 100],
                            "current_volume_percent": 100},
                 "manual_restoration_record_mismatch")
    return {
        "previous_scope_sha256": I39_SCOPE,
        "previous_records_sha256": anchors,
        "manual_restoration_sha256": hashlib.sha256(raw).hexdigest(),
        "reported_volume_percent": 100,
        "disposition": "Manual restoration reported. SDK restoration is unverified. I-31 and I-39 remain on hold.",
    }


def continuation_inventory():
    original = inventory()
    preflight = {**original[10], "prior_ordinal": None, "purpose": "reconcile the reported volume"}
    remaining = [{**row, "prior_ordinal": row["ordinal"]}
                 for row in original[12:] if row["effect"] == "read-only"]
    return [{**row, "ordinal": index} for index, row in enumerate([preflight, *remaining], 1)]


def plan(fixture, binaries, continuation=False):
    live.require(sys.platform == "win32" and sys.getwindowsversion().build >= 22000,
                 "windows_11_required")
    live.require(not any(name in os.environ for name in live.CI_NAMES), "ci_denied")
    live.require(not live.git("status", "--porcelain=v1", "--untracked-files=all"),
                 "clean_committed_revision_required")
    live.require(not fixture.is_relative_to(live.ROOT), "fixture_must_be_outside_checkout")
    failure, disposition, fixture_id, manifest = prior_failure()
    live.require(m8_fixtures.verify(fixture) == (fixture_id, manifest), "prior_failure_fixture_mismatch")
    process = live.verify_profile()
    artifacts = {}
    for toolchain, path in zip(live.TOOLCHAINS, binaries, strict=True):
        live.require(path.suffix.lower() == ".exe" and not path.is_relative_to(live.ROOT),
                     "scratch_test_executable_required")
        artifacts[toolchain] = {"test_sha256": live.digest(path), **live.compiler(toolchain)}
    document = {
        "revision": live.git("rev-parse", "HEAD"),
        "tree": live.git("rev-parse", "HEAD^{tree}"),
        "lockfile_sha256": live.digest(live.ROOT / "Cargo.lock"),
        "profile": {"name": "steam-paid", "app": 629520, "build": 25351065, "product": live.PRODUCT,
                    "rc": live.RC, "image_sha256": live.STEAM_IMAGE, "process_ref": process_ref(process)},
        "fixture": {"id": fixture_id, "manifest_sha256": manifest, "namespace_sha256": fixture_namespace(fixture),
                    "ordered_baseline": [clip[0] for clip in m8_fixtures.CLIPS[:3]]},
        "prior_failure": {"sha256": failure, "operator_observation_sha256": disposition,
                          "operator_observation": "Unicode clip absent. No manual changes or restoration.",
                          "disposition": "Verify the ordered disposable baseline. I-31 remains on hold."},
        "cases": inventory(),
        "artifacts": artifacts,
        "limits": {"campaign_seconds": LIMIT, "child_seconds": live.DEADLINE,
                   "reap_seconds": live.REAP, "diagnostic_bytes": live.CAPTURE,
                   "parallel_children": 1, "recording_seconds": 0, "automatic_retries": 0},
        "mutation": "Only SetVolume(37) while stopped and unmuted, then restore the measured prior volume",
        "preconditions": ["No concurrent Soundpad operations or fixture changes",
                          "Soundpad is stopped and initial volume is unmuted, nonzero and different from 37"],
        "stop": "STOP file prevents new cases. Ctrl+C stops and holds the current attempt.",
    }
    if continuation:
        document["continuation"] = continuation_evidence(fixture, fixture_id, manifest)
        document["cases"] = continuation_inventory()
        document["mutation"] = "none"
        document["preconditions"][1] = "Read-only preflight verifies stopped, unmuted Soundpad volume 100"
    return document, process


class Permit:
    def __init__(self, document, scope, process, directory, deadline):
        self.document = document
        self.scope = scope
        self.process = process
        self.directory = directory
        self.deadline = deadline
        self.completed = 0

    def available(self):
        live.require(not (self.directory / "STOP").exists(), "campaign_stop_requested")
        live.require(self.deadline - time.monotonic() >= live.DEADLINE + live.REAP,
                     "campaign_deadline")

    def check(self, args, selector, scenario, fixture_identity, revision):
        self.available()
        live.require(self.completed < len(self.document["cases"]), "campaign_inventory_exhausted")
        row = self.document["cases"][self.completed]
        actual = (args.toolchain, args.case, args.subcase, selector, bool(args.mutation))
        expected = (row["toolchain"], row["case"], row["subcase"], row["selector"], row["effect"] == "mutation")
        live.require(actual == expected and bool(scenario) == (fixture_identity is not None),
                     "campaign_case_differs_from_approval")
        live.require(revision == self.document["revision"] and args.profile == "steam-paid",
                     "campaign_revision_or_profile_changed")
        fixture = self.document["fixture"]
        if fixture_identity:
            live.require(fixture_identity == (fixture["id"], fixture["manifest_sha256"]),
                         "campaign_fixture_changed")

    def before_child(self, process, record):
        self.available()
        live.require(process == self.process, "campaign_process_changed")
        artifact = self.document["artifacts"][record["toolchain"]]
        live.require(record["test_sha256"] == artifact["test_sha256"]
                     and all(record["compiler"][key] == artifact[key] for key in record["compiler"])
                     and record["tree"] == self.document["tree"]
                     and record["lockfile_sha256"] == self.document["lockfile_sha256"],
                     "campaign_artifact_changed")
        if record["effect"] != "mutation":
            return {}
        receipt = self.directory / f"case-{self.completed:02d}" / "result.json"
        baseline = json.loads(receipt.read_text(encoding="utf-8"))
        prior = baseline["measurements"]["volume_before"]
        live.require((baseline["case"], baseline["subcase"], baseline["outcome"],
                      baseline["settlement"], baseline["campaign_scope_sha256"], baseline["toolchain"]) ==
                     ("I-37", "campaign-volume-baseline", "passed", "confirmed", self.scope, record["toolchain"])
                     and type(prior) is int and 1 <= prior <= 100 and prior != 37,
                     "campaign_volume_baseline_unavailable")
        record["previous_volume"] = prior
        return {"SOUNDPAD_M8_EXPECTED_VOLUME": str(prior)}

    def complete(self, record, result):
        if (record["case"], record["subcase"]) == ("I-37", "campaign-volume-baseline"):
            prior = record.get("measurements", {}).get("volume_before")
            live.require(type(prior) is int and 1 <= prior <= 100 and prior != 37,
                         "campaign_volume_baseline_unavailable")
            if "continuation" in self.document:
                live.require(prior == self.document["continuation"]["reported_volume_percent"],
                             "campaign_manual_restoration_mismatch")
        if record["effect"] == "mutation":
            output = result.output.decode("ascii", errors="replace")
            live.require(len(re.findall(r"(?m)^M8_RESTORATION volume\r?$", output)) == 1,
                         "campaign_restore_evidence_missing")
            record["restoration"] = "sdk-verified-original-volume"
            record["generated_media_unchanged"] = True
        record["effect_evidence"] = "sdk-assertions-verified"


def run(document, process, fixture, binaries, approval):
    scope = scope_digest(document)
    live.require(approval == scope, "campaign_approval_scope_mismatch")
    live.require(document["fixture"]["namespace_sha256"] == fixture_namespace(fixture),
                 "campaign_evidence_namespace_changed")
    fixture_id = document["fixture"]["id"]
    directory = original_root(fixture, fixture_id)
    if "continuation" in document:
        live.require(document["cases"] == continuation_inventory(), "continuation_inventory_changed")
        live.require(document["continuation"] ==
                     continuation_evidence(fixture, fixture_id, document["fixture"]["manifest_sha256"]),
                     "continuation_evidence_changed")
        directory = directory.with_name(directory.name + "-post-i39")
    try:
        directory.mkdir()
    except FileExistsError as error:
        raise live.Denied("campaign_root_already_reserved") from error
    live.store_result(directory / "approved.json", {"scope_sha256": scope, **document})
    permit = Permit(document, scope, process, directory, time.monotonic() + LIMIT)
    executables = dict(zip(live.TOOLCHAINS, binaries, strict=True))
    reason = "unexpected_campaign_error"
    try:
        for row in document["cases"]:
            permit.available()
            toolchain = row["toolchain"]
            args = argparse.Namespace(case=row["case"], subcase=row["subcase"], profile="steam-paid",
                                      toolchain=toolchain, fixture_root=fixture,
                                      mutation=row["effect"] == "mutation", exe=executables[toolchain],
                                      sha256=document["artifacts"][toolchain]["test_sha256"],
                                      evidence_directory=directory / f"case-{row['ordinal']:02d}")
            if not live.launch(args, permit):
                reason = "case_failed"
                break
            permit.completed += 1
        else:
            reason = "completed"
    except live.Denied as error:
        reason = str(error)
    except KeyboardInterrupt:
        reason = "operator_interrupted"
    finally:
        live.store_result(directory / "summary.json", {"scope_sha256": scope, "completed": permit.completed,
                                                       "planned": len(document["cases"]), "reason": reason})
    return reason == "completed"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixture-root", type=Path, required=True)
    parser.add_argument("--rust-1-100-1-exe", type=Path, required=True)
    parser.add_argument("--rust-1-88-0-exe", type=Path, required=True)
    parser.add_argument("--continue-after-i39", action="store_true",
                        help="Plan only the remaining read-only cases after manual volume reconciliation.")
    parser.add_argument("--approve", help="SHA-256 of the explicitly approved plan. Omit to print the plan only.")
    args = parser.parse_args()
    try:
        fixture = args.fixture_root.resolve(strict=True)
        binaries = tuple(path.resolve(strict=True) for path in (args.rust_1_100_1_exe, args.rust_1_88_0_exe))
        document, process = plan(fixture, binaries, continuation=args.continue_after_i39)
        if args.approve is None:
            print(json.dumps({"scope_sha256": scope_digest(document), **document}, indent=2))
            return 0
        return 0 if run(document, process, fixture, binaries, args.approve) else 1
    except live.Denied as error:
        print(f"M8 campaign denied {error}", file=sys.stderr)
    except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError):
        print("M8 campaign metadata or evidence unavailable", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
