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
AUDIT = ("I-37", "campaign-audit")
MUTE = ("I-40", "campaign-mute-round-trip")
READS = (("I-18", "all-count"), ("I-26", "fixture-title"), ("I-27", "idle"),
         ("I-37", "maximum"), ("I-38", "unmuted-baseline"))
IDLE = {("I-19", "idle"): "GetPlaybackPositionInMs", ("I-20", "idle"): "GetPlaybackDurationInMs"}
DEPENDENTS = {("I-37", "maximum"): {MUTE}, ("I-38", "unmuted-baseline"): {MUTE}}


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


def coverage():
    catalog = live.scenario_catalog()
    selected = {key(item) for item in inventory()}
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
    report = []
    for selection, entry in catalog.items():
        form = int(selection[0][2:])
        if selection in selected:
            disposition = "planned"
        elif selection in covered:
            disposition = "previous_read_only_pass"
        else:
            reason = blockers.get(form)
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


def plan(fixture, binaries):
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
    return document, process


class Permit(campaign.Permit):
    def before_child(self, process, record):
        # The mute case verifies its own exact stopped, unmuted volume-100
        # baseline; the old SetVolume case uses a different receipt protocol.
        return super().before_child(process, {**record, "effect": "read-only"})

    def complete(self, record, result):
        if (record["case"], record["subcase"]) == AUDIT:
            live.require(record.get("measurements", {}).get("volume_before") == 100,
                         "qualification_baseline_unverified")
        if record["effect"] == "mutation":
            live.require((record["case"], record["subcase"]) == MUTE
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
    command = IDLE.get(key(item))
    return (command is not None and result.get("child_failure_stage") == "query"
            and result.get("unknown_read_value") == command)


def run(document, process, fixture, binaries, approval):
    scope = campaign.scope_digest(document)
    live.require(approval == scope, "qualification_scope_mismatch")
    live.require(document["cases"] == inventory()
                 and document["qualification"]["audit_by_toolchain"] == [row(t, AUDIT) for t in live.TOOLCHAINS]
                 and document["fixture"]["namespace_sha256"] == campaign.fixture_namespace(fixture),
                 "qualification_plan_changed")
    live.require(document["qualification"]["continuation_receipts_sha256"] == preflight(document, fixture),
                 "qualification_prerequisites_changed")
    original = campaign.original_root(fixture, document["fixture"]["id"])
    directory = original.with_name(original.name + "-qualification")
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
    args = parser.parse_args()
    try:
        fixture = args.fixture_root.resolve(strict=True)
        binaries = tuple(path.resolve(strict=True) for path in (args.rust_1_100_1_exe, args.rust_1_88_0_exe))
        document, process = plan(fixture, binaries)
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
