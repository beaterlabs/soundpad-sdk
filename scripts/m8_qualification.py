"""Bounded Steam paid qualification with an explicit quarantine and audit policy."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import sys
import time

import m8_campaign as campaign
import m8_live as live


BASE = live.ROOT / "docs/reviews/evidence/m8/m8-continuation-e1d911a"
BASE_SCOPE = "220316f94e8ee575a23dafcee1ecf9b0b2a27bc87ffc85b9319e85002902d3cf"
MUTE_ATTEMPT = BASE.with_name("m8-qualification-95f1d8c")
MUTE_SCOPE = "78f0cc169e5fe7b50bf2e5b8beb37d537eb04b10ca402ea73a473c9ffa85d2da"
MUTE_CONFIRMATION = BASE.with_name("m8-i40-operator-confirmation.json")
RESTORED = BASE.with_name("m8-post-i40-ccdcf0b")
RESTORED_SCOPE = "22afd8ee85a2612fa4b7e48f2ec09250e1e0e32e9116431e590ca9c193f5bb93"
OBSERVATIONS = BASE.with_name("m8-observations-0e01bc0")
OBSERVATION_SCOPE = "cf506644ddb4881a29772d04f914ccda3d2a0dba5c8ca011f94c47c228f7b738"
AUDIT = ("I-37", "campaign-audit")
MUTE = ("I-40", "campaign-mute-round-trip")
READS = (("I-18", "all-count"), ("I-26", "fixture-title"), ("I-27", "idle"),
         ("I-37", "maximum"), ("I-38", "unmuted-baseline"))
IDLE = {("I-19", "idle"): "GetPlaybackPositionInMs", ("I-20", "idle"): "GetPlaybackDurationInMs"}
DEPENDENTS = {("I-37", "maximum"): {MUTE}, ("I-38", "unmuted-baseline"): {MUTE}}
FIXTURE_READS = {
    ("I-26", "campaign-title-observation"): ("AmbiguousResponse", {"GetTitleText"}),
    ("I-21", "campaign-position-observation"): ("UnknownValue", {"GetRecordingPositionInMs"}),
    ("I-22", "campaign-peak-observation"): ("UnknownValue", {"GetRecordingPeak"}),
    **{(form, f"campaign-category-{variant}"): ("InvalidXml", commands)
       for form, commands in (("I-53", {"GetCategories"}), ("I-54", {"GetCategories", "GetCategory"}))
       for variant in ("metadata", "sounds", "icons", "both")},
}
OBSERVATION_METRICS = {
    "campaign-title-observation": {"title_length", "title_fixture_marker", "title_product_marker"},
    "campaign-position-observation": {"recording_position_nonzero"},
    "campaign-peak-observation": {"recording_peak_nonzero"},
}
CATEGORY_METRICS = {"category_count", "category_sound_entries", "category_icon_fields"}
NO_CATEGORY_DEPENDENTS = {selection for selection in FIXTURE_READS if selection[0] == "I-54"}
SPARSE_READS = {("I-54", f"campaign-sparse-{variant}"): ("InvalidXml", {"GetCategories", "GetCategory"})
                for variant in ("metadata", "sounds", "icons", "both")}


def key(row):
    return row["case"], row["subcase"]


def row(toolchain, selection):
    case, subcase = selection
    entry = live.scenario_catalog()[selection]
    effect = "mutation" if selection == MUTE else "read-only"
    live.require(entry["setup"] == "fixture" and entry["effect"] == effect, "qualification_catalog_changed")
    return {"toolchain": toolchain, "case": case, "subcase": subcase, "effect": effect,
            "selector": f"live_fixture_{'mutation' if effect == 'mutation' else 'query'}"}


def inventory():
    # Run all independent reads before the reversible mute trials.
    rows = [row(toolchain, selection) for toolchain in live.TOOLCHAINS
            for selection in (AUDIT, *READS, *IDLE)]
    rows.extend(row(toolchain, selection) for toolchain in live.TOOLCHAINS for selection in (MUTE, AUDIT))
    return [{**item, "ordinal": index} for index, item in enumerate(rows, 1)]


def post_mute_inventory():
    final_audits = [item for item in inventory() if item["ordinal"] in (18, 20)]
    live.require([item["toolchain"] for item in final_audits] == list(live.TOOLCHAINS)
                 and all(key(item) == AUDIT and item["effect"] == "read-only" for item in final_audits),
                 "post_mute_inventory_not_read_only")
    return [{**item, "prior_ordinal": item["ordinal"], "ordinal": index}
            for index, item in enumerate(final_audits, 1)]


def observation_inventory(sparse=False):
    cases = SPARSE_READS if sparse else FIXTURE_READS
    rows = [row(toolchain, selection) for toolchain in live.TOOLCHAINS
            for selection in (AUDIT, *cases, AUDIT)]
    live.require(all(item["effect"] == "read-only" for item in rows), "observation_inventory_not_read_only")
    return [{**item, "ordinal": index} for index, item in enumerate(rows, 1)]


def sparse_reference(document, original):
    source = original.with_name(original.name + "-qualification-post-i40-observations")
    live.require(not any((source / name).exists() for name in (".active-invocation", "STOP"))
                 and not any(source.glob("*/.active-invocation")), "prior_observation_held")
    checksums = (OBSERVATIONS / "SHA256SUMS").read_text(encoding="ascii").splitlines()
    anchors = {}
    records = {}
    for name in ("approved.json", "summary.json", "attempt-08.json", "attempt-21.json", "audit-09.json"):
        raw = (OBSERVATIONS / name).read_bytes().replace(b"\r\n", b"\n")
        relative = name if not name.startswith(("attempt-", "audit-")) else name[:-5] + "/case/result.json"
        anchors[name] = hashlib.sha256(raw).hexdigest()
        live.require(f"{anchors[name]}  {name}" in checksums
                     and (source / relative).read_bytes().replace(b"\r\n", b"\n") == raw,
                     "prior_observation_receipt_changed")
        records[name] = json.loads(raw)
    previous = records["approved.json"]
    live.require(previous.pop("scope_sha256") == OBSERVATION_SCOPE == campaign.scope_digest(previous)
                 and previous["cases"] == observation_inventory()
                 and previous["fixture"] == document["fixture"] and previous["profile"] == document["profile"]
                 and previous["restored_fixture"] == document["restored_fixture"], "prior_observation_identity_changed")
    summary = records["summary.json"]
    live.require(summary["scope_sha256"] == OBSERVATION_SCOPE and summary["reason"] == "completed_with_quarantine"
                 and [row["ordinal"] for row in summary["results"]] == list(range(1, 27))
                 and summary["results"][8]["outcome"] == "blocked", "prior_observation_incomplete")
    for name, toolchain in zip(("attempt-08.json", "attempt-21.json"), live.TOOLCHAINS, strict=True):
        receipt = records[name]
        live.require(key(receipt) == ("I-53", "campaign-category-both") and receipt["toolchain"] == toolchain
                     and receipt["campaign_scope_sha256"] == OBSERVATION_SCOPE
                     and receipt["outcome"] == "passed" and receipt["settlement"] == "confirmed"
                     and receipt["measurements"] == {"category_count": 1, "category_sound_entries": 0,
                                                     "category_icon_fields": 1}, "sparse_category_reference_missing")
    audit = records["audit-09.json"]
    live.require(key(audit) == AUDIT and audit["outcome"] == "passed" and audit["settlement"] == "confirmed"
                 and audit["campaign_scope_sha256"] == OBSERVATION_SCOPE
                 and audit["measurements"]["volume_before"] == 100, "sparse_category_recovery_unverified")
    return {"observations_scope_sha256": OBSERVATION_SCOPE, "receipt_lf_sha256": anchors}


def restored_evidence(document, original):
    source = original.with_name(original.name + "-qualification-post-i40")
    live.require(not any((source / name).exists() for name in (".active-invocation", "STOP", "first-failure.json"))
                 and not any(source.glob("*/.active-invocation")), "restored_qualification_held")
    checksums = (RESTORED / "SHA256SUMS").read_text(encoding="ascii").splitlines()
    records = {}
    anchors = {}
    for name, relative in (("approved.json", "approved.json"), ("summary.json", "summary.json"),
                           ("attempt-01.json", "attempt-01/case/result.json"),
                           ("attempt-02.json", "attempt-02/case/result.json")):
        raw = (RESTORED / name).read_bytes().replace(b"\r\n", b"\n")
        anchors[name] = hashlib.sha256(raw).hexdigest()
        live.require(f"{anchors[name]}  {name}" in checksums
                     and (source / relative).read_bytes().replace(b"\r\n", b"\n") == raw,
                     "restored_qualification_receipt_changed")
        records[name] = json.loads(raw)
    previous = records["approved.json"]
    live.require(previous.pop("scope_sha256") == RESTORED_SCOPE == campaign.scope_digest(previous)
                 and previous["cases"] == post_mute_inventory() and previous["post_mute"] == document["post_mute"]
                 and previous["fixture"] == document["fixture"] and previous["profile"] == document["profile"],
                 "restored_qualification_identity_changed")
    expected_results = []
    for slot in previous["cases"]:
        case = records[f"attempt-{slot['ordinal']:02d}.json"]
        live.require(key(case) == AUDIT and case["campaign_scope_sha256"] == RESTORED_SCOPE
                     and case["toolchain"] == slot["toolchain"] and case["process_ref"] == previous["profile"]["process_ref"]
                     and case["fixture_manifest_sha256"] == previous["fixture"]["manifest_sha256"]
                     and case["outcome"] == "passed" and case["settlement"] == "confirmed"
                     and case["measurements"]["volume_before"] == 100, "restored_qualification_audit_missing")
        expected_results.append({k: slot[k] for k in ("ordinal", "case", "subcase", "toolchain")} | {"outcome": "passed"})
    live.require(records["summary.json"] == {"scope_sha256": RESTORED_SCOPE, "reason": "completed",
                                             "results": expected_results, "planned": 2},
                 "restored_qualification_summary_changed")
    return {"previous_scope_sha256": RESTORED_SCOPE, "receipt_lf_sha256": anchors}


def post_mute_evidence(document, original):
    source = original.with_name(original.name + "-qualification")
    live.require(not any((source / name).exists() for name in
                         (".active-invocation", "STOP", "attempt-18", "attempt-19", "attempt-20"))
                 and not any(source.glob("*/.active-invocation")), "prior_qualification_held")
    checksums = (MUTE_ATTEMPT / "SHA256SUMS").read_text(encoding="ascii").splitlines()
    records = {}
    anchors = {}
    for name, relative in (("approved.json", "approved.json"), ("summary.json", "summary.json"),
                           ("first-failure.json", "first-failure.json"),
                           ("attempt-17.json", "attempt-17/case/result.json")):
        raw = (MUTE_ATTEMPT / name).read_bytes().replace(b"\r\n", b"\n")
        anchors[name] = hashlib.sha256(raw).hexdigest()
        live.require(f"{anchors[name]}  {name}" in checksums
                     and (source / relative).read_bytes().replace(b"\r\n", b"\n") == raw,
                     "prior_qualification_receipt_changed")
        records[name] = json.loads(raw)
    approved = records["approved.json"]
    live.require(approved.pop("scope_sha256") == MUTE_SCOPE == campaign.scope_digest(approved)
                 and approved["cases"] == inventory()
                 and approved["fixture"] == document["fixture"] and approved["profile"] == document["profile"],
                 "prior_qualification_identity_changed")
    summary = records["summary.json"]
    live.require(summary["scope_sha256"] == MUTE_SCOPE and summary["planned"] == len(inventory())
                 and summary["reason"] == "unresolved_first_failure"
                 and [item["ordinal"] for item in summary["results"]] == list(range(1, 18))
                 and summary["results"][-1] == {"ordinal": 17, "case": MUTE[0], "subcase": MUTE[1],
                                                "toolchain": live.TOOLCHAINS[0], "outcome": "failed"},
                 "prior_qualification_summary_changed")
    failure = records["attempt-17.json"]
    live.require(failure == json.loads((source / "attempt-17/first-failure.json").read_bytes())
                 and key(failure) == MUTE and failure["campaign_scope_sha256"] == MUTE_SCOPE
                 and (failure["outcome"], failure["settlement"], failure["restoration"], failure["delivery"]) ==
                 ("failed", "confirmed", "unverified", "possibly-executed"), "prior_mute_failure_changed")
    manual = MUTE_CONFIRMATION.read_bytes().replace(b"\r\n", b"\n")
    live.require(json.loads(manual) == {"failed_receipt_lf_sha256": anchors["attempt-17.json"],
                                      "source": "maintainer-ui-report", "playback": "stopped",
                                      "speaker_muted": False, "volume_percent": 100},
                 "operator_confirmation_mismatch")
    return {"previous_scope_sha256": MUTE_SCOPE, "receipt_lf_sha256": anchors,
            "operator_confirmation_lf_sha256": hashlib.sha256(manual).hexdigest(),
            "unattempted_mutation_on_hold": 19}


def preflight(document, fixture):
    archived = {}
    checksums = (BASE / "SHA256SUMS").read_text(encoding="ascii").splitlines()
    original = campaign.original_root(fixture, document["fixture"]["id"])
    source = original.with_name(original.name + "-post-i39")
    live.require(not any((source / name).exists() for name in ("first-failure.json", ".active-invocation", "STOP")),
                 "continuation_root_held")
    for name, relative in (("approved.json", "approved.json"), ("summary.json", "summary.json"),
                           ("case-01.json", "case-01/result.json"), ("case-14.json", "case-14/result.json")):
        payload = (BASE / name).read_bytes().replace(b"\r\n", b"\n")
        digest = hashlib.sha256(payload).hexdigest()
        live.require(f"{digest}  {name}" in checksums
                     and (source / relative).read_bytes().replace(b"\r\n", b"\n") == payload,
                     "continuation_receipt_changed")
        archived[name] = (json.loads(payload), digest)
    approved = archived["approved.json"][0]
    approved_scope = approved.pop("scope_sha256")
    live.require(approved_scope == BASE_SCOPE == campaign.scope_digest(approved)
                 and approved["cases"] == campaign.continuation_inventory()
                 and approved["fixture"] == document["fixture"], "continuation_scope_changed")
    live.require(archived["summary.json"][0] ==
                 {"scope_sha256": BASE_SCOPE, "completed": 14, "planned": 14, "reason": "completed"},
                 "continuation_incomplete")
    for name in ("case-01.json", "case-14.json"):
        result = archived[name][0]
        live.require(result["outcome"] == "passed" and result["settlement"] == "confirmed"
                     and result["campaign_scope_sha256"] == BASE_SCOPE, "continuation_audit_missing")
    return {name: digest for name, (_, digest) in archived.items()}


def coverage(observe=False, sparse=False):
    catalog = live.scenario_catalog()
    selected = {key(item) for item in (observation_inventory(sparse) if observe else inventory())}
    covered = {key(item) for item in campaign.continuation_inventory()}
    blockers = {
        31: "Unicode append outcome unresolved", 32: "depends on unresolved Unicode insertion",
        39: "volume mutation outcome unresolved", 46: "depends on Unicode insertion and verified category fixture",
        9: "bounded capture termination and output restoration are unverified",
        10: "requires an independently bounded active capture",
        21: "recording state is not independently established",
        22: "recording state is not independently established",
        47: "bounded capture termination and output restoration are unverified",
        48: "bounded capture termination and output restoration are unverified",
    }
    quarantine = {}
    if observe:
        covered.update((set(READS) - {("I-26", "fixture-title")}) | IDLE.keys())
        quarantine[("I-26", "fixture-title")] = "named fixture title assertion failed; renamed library unavailable"
        blockers[40] = "mute mutation and original automatic restoration unresolved"
    if sparse:
        covered.update(set(FIXTURE_READS) - NO_CATEGORY_DEPENDENTS)
        quarantine.update(dict.fromkeys(NO_CATEGORY_DEPENDENTS, "populated category prerequisite absent"))
    report = []
    for selection, entry in catalog.items():
        form = int(selection[0][2:])
        if selection in selected:
            disposition = "planned"
        elif selection in covered:
            disposition = "previous_read_only_pass"
        else:
            reason = quarantine.get(selection, blockers.get(form))
            if reason is None:
                if entry["setup"].startswith("requires-"):
                    reason = entry["setup"]
                elif form < 9 or form in (42, 55, 56, 57):
                    reason = "safe playback level, route or playback fixture oracle unavailable"
                elif form in range(49, 55) or form == 45:
                    reason = "independently identified category fixture and restoration unavailable"
                else:
                    reason = "required app state, independent effect oracle or restoration unavailable"
            disposition = reason
        report.append({"case": selection[0], "subcase": selection[1], "disposition": disposition})
    return report


def plan(fixture, binaries, post_mute=False, observe=False, sparse=False):
    document, process = campaign.plan(fixture, binaries, continuation=True)
    document["qualification"] = {"continuation_receipts_sha256": preflight(document, fixture),
                                 "audit_by_toolchain": [row(t, AUDIT) for t in live.TOOLCHAINS],
                                 "candidate_catalog": coverage(),
                                 "quarantine": "Read-only assertion or recognized unknown value, complete evidence, then an independent audit",
                                 "dependent_cases": {"/".join(k): sorted("/".join(x) for x in v)
                                                     for k, v in DEPENDENTS.items()}}
    document["cases"] = inventory()
    document["mutation"] = "Two reversible mute trials only. No audio playback or recording."
    document["limits"]["maximum_recovery_audits"] = len(READS) + len(IDLE)
    if post_mute or observe or sparse:
        original = campaign.original_root(fixture, document["fixture"]["id"])
        document["post_mute"] = post_mute_evidence(document, original)
        document["cases"] = post_mute_inventory()
        document["mutation"] = "None. Only settle the two pending read-only baseline audits."
        document["limits"]["maximum_recovery_audits"] = 0
        document["qualification"].pop("candidate_catalog")
    if observe or sparse:
        document["restored_fixture"] = restored_evidence(document, original)
        document["cases"] = observation_inventory(sparse)
        document["mutation"] = "None. Only read-only observations against the existing generated-clip library."
        document["limits"]["maximum_recovery_audits"] = len(FIXTURE_READS)
        document["qualification"]["candidate_catalog"] = coverage(observe=True, sparse=sparse)
        document["qualification"]["quarantine"] = (
            "Complete settled read-only assertion mismatches, case-matched protocol errors, or missing "
            "fixture category require a passing independent fixture audit before continuation."
        )
        document["qualification"]["dependent_cases"] = {
            "no_fixture_category": sorted("/".join(selection) for selection in NO_CATEGORY_DEPENDENTS)
        }
    if sparse:
        document["sparse_category"] = sparse_reference(document, original)
        document["limits"]["maximum_recovery_audits"] = len(SPARSE_READS)
        document["qualification"]["quarantine"] = (
            "Settled read-only assertion mismatches, matched XML rejection or GetCategory application rejection "
            "require a passing independent fixture audit."
        )
        document["qualification"]["dependent_cases"] = {}
    return document, process


class Permit(campaign.Permit):
    def before_child(self, process, record):
        # The mute case verifies its own exact stopped, unmuted volume-100
        # baseline; the old SetVolume case uses a different receipt protocol.
        return super().before_child(process, {**record, "effect": "read-only"})

    def complete(self, record, result):
        selection = key(record)
        if selection == AUDIT:
            live.require(record.get("measurements", {}).get("volume_before") == 100,
                         "qualification_baseline_unverified")
        if selection in FIXTURE_READS or selection in SPARSE_READS:
            measurements = record.get("measurements", {})
            expected = OBSERVATION_METRICS.get(selection[1], CATEGORY_METRICS)
            live.require(set(measurements) == expected and all(type(v) is int and v >= 0 for v in measurements.values())
                         and all(value in (0, 1) for name, value in measurements.items()
                                 if name.endswith(("_marker", "_nonzero"))), "observation_evidence_missing")
        if record["effect"] == "mutation":
            live.require(selection == MUTE
                         and len(re.findall(rb"(?m)^M8_RESTORATION mute\r?$", result.output)) == 1,
                         "qualification_mute_restoration_unverified")
            record["restoration"] = "sdk-verified-unmuted"
            record["generated_media_unchanged"] = True
            record["effect_evidence"] = "sdk-assertions-verified"
        else:
            super().complete(record, result)


def recoverable(item, result):
    # Exit 101 with this receipt is an isolated typed observation. An
    # unclassified transport/SDK failure or any mutation still seals all work.
    if (item["effect"] != "read-only" or key(item) == AUDIT
        or result.get("outcome") != "failed" or result.get("reason") != "child_failed"
        or result.get("exit_code") != 101 or result.get("settlement") != "confirmed"
        or result.get("connect_attempts_observed") != 1 or result.get("diagnostic_bytes_discarded") != 0
        or result.get("followup_failure") is not None or result.get("timed_out") is not False
        or not all(result.get(k) is True for k in ("child_reaped", "diagnostics_complete", "grant_delivered"))):
        return False
    if result.get("child_failure_stage") == "observation_mismatch":
        return True
    selection = key(item)
    reads = FIXTURE_READS | SPARSE_READS
    if selection in reads:
        if selection in NO_CATEGORY_DEPENDENTS and result.get("child_failure_stage") == "no_fixture_category":
            return True
        if selection in SPARSE_READS and result.get("child_failure_stage") == "query":
            application = result.get("read_application_failure", {})
            if application.get("command") == "GetCategory" and type(application.get("code")) is int:
                return True
        kind, commands = reads[selection]
        typed = result.get("read_protocol_failure", {})
        return (result.get("child_failure_stage") == "query" and typed.get("kind") == kind
                and typed.get("command") in commands)
    command = IDLE.get(selection)
    return (command is not None and result.get("child_failure_stage") == "query"
            and result.get("unknown_read_value") == command)


def run(document, process, fixture, binaries, approval):
    scope = campaign.scope_digest(document)
    post_mute = "post_mute" in document
    observe = "restored_fixture" in document
    sparse = "sparse_category" in document
    expected_cases = observation_inventory(sparse) if observe else post_mute_inventory() if post_mute else inventory()
    live.require(approval == scope, "qualification_scope_mismatch")
    live.require(document["cases"] == expected_cases and (not observe or post_mute) and (not sparse or observe)
                 and document["qualification"]["audit_by_toolchain"] == [row(t, AUDIT) for t in live.TOOLCHAINS]
                 and document["fixture"]["namespace_sha256"] == campaign.fixture_namespace(fixture),
                 "qualification_plan_changed")
    live.require(document["qualification"]["continuation_receipts_sha256"] == preflight(document, fixture),
                 "qualification_prerequisites_changed")
    original = campaign.original_root(fixture, document["fixture"]["id"])
    suffix = "-qualification"
    if post_mute:
        live.require(document["post_mute"] == post_mute_evidence(document, original),
                     "post_mute_evidence_changed")
        suffix += "-post-i40"
    if observe:
        live.require(document["restored_fixture"] == restored_evidence(document, original),
                     "restored_qualification_evidence_changed")
        suffix += "-observations"
    if sparse:
        live.require(document["sparse_category"] == sparse_reference(document, original), "sparse_reference_changed")
        suffix += "-sparse"
    directory = original.with_name(original.name + suffix)
    try:
        directory.mkdir()
    except FileExistsError as error:
        raise live.Denied("qualification_already_reserved") from error
    live.store_result(directory / "approved.json", {"scope_sha256": scope, **document})
    deadline = time.monotonic() + campaign.LIMIT
    executables = dict(zip(live.TOOLCHAINS, binaries, strict=True))
    permit = Permit(document, scope, process, directory, deadline)
    quarantine = set()
    results = []
    reason = "unexpected_qualification_error"

    def attempt(item, active, parent):
        active.available()
        parent.mkdir()
        toolchain = item["toolchain"]
        args = argparse.Namespace(case=item["case"], subcase=item["subcase"], profile="steam-paid",
                                  toolchain=toolchain, fixture_root=fixture, mutation=item["effect"] == "mutation",
                                  exe=executables[toolchain], sha256=document["artifacts"][toolchain]["test_sha256"],
                                  evidence_directory=parent / "case")
        ok = live.launch(args, active)
        receipt = (parent / "case" / "result.json").read_bytes()
        result = json.loads(receipt)
        live.require(result["campaign_scope_sha256"] == scope and result["toolchain"] == toolchain
                     and key(result) == key(item)
                     and result["effect"] == item["effect"] and result["selector"] == item["selector"],
                     "qualification_result_scope_mismatch")
        if not ok:
            live.require((parent / "first-failure.json").read_bytes() == receipt,
                         "qualification_failure_evidence_mismatch")
            return result
        live.require(result["outcome"] == "passed" and result["settlement"] == "confirmed",
                     "qualification_pass_evidence_missing")
        return None

    try:
        for index, item in enumerate(document["cases"]):
            permit.completed = index
            slot = {"ordinal": item["ordinal"], "case": item["case"], "subcase": item["subcase"],
                    "toolchain": item["toolchain"]}
            if key(item) in quarantine:
                results.append({**slot, "outcome": "quarantined"})
                continue
            parent = directory / f"attempt-{item['ordinal']:02d}"
            failure = attempt(item, permit, parent)
            if failure is None:
                results.append({**slot, "outcome": "passed"})
                continue
            results.append({**slot, "outcome": "failed"})
            if not (directory / "first-failure.json").exists():
                live.store_result(directory / "first-failure.json", failure)
            if not recoverable(item, failure):
                reason = "unresolved_first_failure"
                break
            audit = next(x for x in document["qualification"]["audit_by_toolchain"]
                         if x["toolchain"] == item["toolchain"])
            audit_permit = Permit({**document, "cases": [audit]}, scope, process, directory, deadline)
            if attempt(audit, audit_permit, directory / f"audit-{item['ordinal']:02d}") is not None:
                reason = "recovery_audit_failed"
                break
            quarantine.add(key(item))
            quarantine.update(DEPENDENTS.get(key(item), ()))
            if failure.get("child_failure_stage") == "no_fixture_category":
                results[-1]["outcome"] = "blocked"
                quarantine.update(NO_CATEGORY_DEPENDENTS)
            results[-1]["after_failure_audit"] = "passed"
        else:
            reason = "completed_with_quarantine" if quarantine else "completed"
    except live.Denied as error:
        reason = str(error)
    except KeyboardInterrupt:
        reason = "operator_interrupted"
    finally:
        live.store_result(directory / "summary.json", {"scope_sha256": scope, "reason": reason,
                                                       "results": results, "planned": len(document["cases"])})
    return reason in ("completed", "completed_with_quarantine")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixture-root", type=Path, required=True)
    parser.add_argument("--rust-1-100-1-exe", type=Path, required=True)
    parser.add_argument("--rust-1-88-0-exe", type=Path, required=True)
    parser.add_argument("--approve")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--continue-after-i40", action="store_true",
                       help="only reconcile the operator-confirmed baseline on both toolchains")
    modes.add_argument("--observe-restored-fixture", action="store_true",
                       help="observe the restored fixture without state-changing operations")
    modes.add_argument("--observe-sparse-category", action="store_true",
                       help="inspect the single empty category observed in both tree projections")
    args = parser.parse_args()
    try:
        fixture = args.fixture_root.resolve(strict=True)
        binaries = tuple(path.resolve(strict=True) for path in (args.rust_1_100_1_exe, args.rust_1_88_0_exe))
        document, process = plan(fixture, binaries, post_mute=args.continue_after_i40,
                                 observe=args.observe_restored_fixture, sparse=args.observe_sparse_category)
        if args.approve is None:
            print(json.dumps({"scope_sha256": campaign.scope_digest(document), **document}, indent=2))
            return 0
        return 0 if run(document, process, fixture, binaries, args.approve) else 1
    except (live.Denied, OSError, ValueError, KeyError, RuntimeError, live.subprocess.SubprocessError) as error:
        print(f"M8 qualification denied {error}" if isinstance(error, live.Denied)
              else "M8 qualification metadata or evidence unavailable", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
