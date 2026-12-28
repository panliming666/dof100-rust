#!/usr/bin/env python3
"""Offline, role-town scope only. Reuse the original ledger's safe read primitives."""
import json
import runpy
import sys
from pathlib import Path

# The existing checker is trusted repository code, not the caller's file.
# Import its local read/validation primitives without running its CLI or
# changing the quest/adventure schema, constants, validation, or output.
_COMMON = runpy.run_path(str(Path(__file__).with_name("check-ui-acceptance-ledger.py")))
Rejected = _COMMON["Rejected"]
require = _COMMON["require"]
fields = _COMMON["fields"]
sha = _COMMON["sha"]
positive_id = _COMMON["positive_id"]
scope_text = _COMMON["scope_text"]
read_explicit_regular = _COMMON["read_explicit_regular"]
CHECKS = _COMMON["CHECKS"]
REPOSITORY = _COMMON["REPOSITORY"]
SOURCE = _COMMON["SOURCE"]

PARENTS = frozenset(("R-010", "R-115", "R-118", "R-119", "R-120", "R-121", "R-168", "R-181", "R-195", "R-196", "R-011", "R-025", "R-063", "R-091", "R-093", "R-187", "R-188", "R-189", "R-191", "R-192", "R-026", "R-104", "R-140", "R-141", "R-142", "R-143", "R-185", "R-032", "R-033", "R-034", "R-095", "R-131", "R-186"))
SUPPLEMENTAL = frozenset(("R-161/C507", "F-141", "O-027"))
RECEIPTS = {
    6: (52215333570, "10115811f3544df10ffdd3ba50a1d69f9f767aca", "isolated-host"),
    13: (52216015494, "afe06515c32f78260da4c5d094c36b521a413c82", "isolated-host"),
    21: (52217708726, "7d2578c36c4f4c66042739dee5864858c0e8df64", "isolated-host"),
    27: (52218816594, "611a76c2f9320df3a1363607058dec47f1672235", "isolated-host"),
    33: (52219877727, "b6814c0b2634a8630e98ba751b7913123617d176", "isolated-host"),
    35: (52220740586, "8413087d2b9fbd1ff1e082f7a8e7d8dbe96f3773", "isolated-host"),
    42: (52221869035, "fb2f6bc3eb4fae32eb330c13086333810f6ff705", "isolated-host"),
    46: (52224438569, "4644dc6af3d2297ef45e15c734bf5dc330bc4956", "isolated-host"),
    55: (52226066311, "93785bd3139b1dc95bd46ebc72ada9cf4359fb25", "isolated-host"),
    62: (52227712107, "793462f7629fc115fb5608f8cb2931f07a9d000f", "isolated-host"),
    75: (52233053001, "588c5317b906160a4c4f621bcebb5b47c221860a", "isolated-host"),
    79: (52235067947, "e4b75b6422972567bc1dff32a5da9c69ff20180c", "component-only"),
    94: (52238751816, "4ef1d7eb5429136cd936462a4197ed4df0a8e4f6", "component-only"),
    98: (52240049593, "dc273c44dd7427368f6df7385cb8eef0b61fd45e", "component-only"),
    102: (52241435335, "ea63345fd18109a3c220ed8cee692a410adde2ec", "component-only"),
    107: (52242777371, "a7ef2175245801d7b1300e81f456cea60b953295", "isolated-host"),
    115: (52247866925, "65c1f7a64631c5eee82df74e9f7d5f0c12b0fd3a", "isolated-host"),
    120: (52249073444, "d42c1d46027a6b6e8d65935ac0534fbd8c89223c", "isolated-host"),
    125: (52250199327, "8c86c3faff887b06528c6f895fe0a7611f55ea99", "isolated-host"),
    134: (52254204409, "314f61ac841159de55b752878752960a70ae21be", "isolated-host"),
    141: (52256255675, "8cdd80a8487fbb920641e0efaf1d3c2210321be4", "isolated-host"),
    151: (52258840398, "51ed4594580a78cd6c2a41dc8c704bbfa043448d", "isolated-host"),
    156: (52261238692, "155251c6803c1f309366b764017a6a7b6bbd43c8", "isolated-host"),
    160: (52262727215, "45806d73808eeea6708b8466e4c3c1e74403fae5", "isolated-host"),
    170: (52265676795, "12411d356a11a389daf2149669b8e5a57e4ddfb9", "component-only"),
}
HISTORICAL = frozenset((52023176795, 52122738593, 52130226227, 52132133818, 52139213813, 52147759909, 52185671842, 52192531425, 52194227842, 52217294244, 52217880224))
# Explicit role-scope evidence references; a PR used by two parent cards is
# still counted once, and supplemental evidence never increases the parent count.
EXPECTED = {
    "R-010": ("verified-narrow", [21], [52217294244]),
    "R-115": ("verified-narrow", [13], []),
    "R-118": ("verified-narrow", [62], []),
    "R-119": ("verified-narrow", [33], []),
    "R-120": ("verified-narrow", [], [52023176795,52185671842]),
    "R-121": ("component-history-only", [79], [52023176795]),
    "R-168": ("verified-narrow", [35], []),
    "R-181": ("verified-narrow", [6], []),
    "R-195": ("verified-narrow", [27], []),
    "R-196": ("verified-narrow", [27], []),
    "R-011": ("verified-narrow", [102,107], []),
    "R-025": ("not-open", [], []),
    "R-063": ("not-open", [], []),
    "R-091": ("verified-narrow", [], [52139213813]),
    "R-093": ("verified-narrow", [151], []),
    "R-187": ("verified-narrow", [115,120,125], []),
    "R-188": ("not-open", [], []),
    "R-189": ("verified-narrow", [134], []),
    "R-191": ("verified-narrow", [160], []),
    "R-192": ("verified-narrow", [], [52217880224]),
    "R-026": ("verified-narrow", [46], []),
    "R-104": ("verified-narrow", [55], []),
    "R-140": ("verified-narrow", [], [52192531425,52185671842]),
    "R-141": ("verified-narrow", [], [52194227842]),
    "R-142": ("verified-narrow", [98], [52185671842,52192531425]),
    "R-143": ("verified-narrow", [], [52130226227]),
    "R-185": ("verified-narrow", [], [52132133818,52147759909]),
    "R-032": ("not-open", [], []),
    "R-033": ("partial-view-only", [75], []),
    "R-034": ("not-open", [], []),
    "R-095": ("verified-narrow", [], [52122738593]),
    "R-131": ("verified-narrow", [42], []),
    "R-186": ("component-only", [94], []),
    "R-161/C507": ("verified-narrow", [141], []),
    "F-141": ("verified-narrow", [156], []),
    "O-027": ("component-only", [170], []),
}


def validate(raw):
    record = json.loads(raw.decode("utf-8", errors="strict"),
                        object_pairs_hook=_COMMON["no_duplicate_keys"],
                        parse_constant=_COMMON["invalid_constant"])
    fields(record, {"schemaVersion", "repository", "sourceCommit", "devSnapshot",
                    "provenance", "scope", "receipts", "historicalReceipts",
                    "cards", "supplemental"})
    require(type(record["schemaVersion"]) is int and record["schemaVersion"] == 1
            and record["repository"] == REPOSITORY and record["sourceCommit"] == SOURCE
            and record["devSnapshot"] == "fcd25878a6aef8fd5af0e68b564d675caaa341e1"
            and record["provenance"] == "merged-pr-and-actions-metadata"
            and record["scope"] == "role-town-privilege-narrow-paths", "unsupported-ledger")
    receipts = record["receipts"]
    require(isinstance(receipts, list) and len(receipts) == len(RECEIPTS))
    indexed, runs, heads = set(), set(), set()
    for receipt in receipts:
        fields(receipt, {"pr", "run", "headCommit", "base", "merged",
                         "workflowConclusion", "kind", "visualProof"})
        pr, run, head = receipt["pr"], receipt["run"], receipt["headCommit"]
        require(positive_id(pr) and positive_id(run) and sha(head)
                and pr not in indexed and run not in runs and head not in heads
                and RECEIPTS.get(pr) == (run, head, receipt["kind"]),
                "invalid-interface-evidence")
        require(receipt["base"] == "dev" and receipt["merged"] is True
                and receipt["workflowConclusion"] == "success", "invalid-interface-evidence")
        require(receipt["visualProof"] is False, "visual-not-run-only")
        indexed.add(pr)
        runs.add(run)
        heads.add(head)
    require(indexed == set(RECEIPTS), "missing-or-duplicate-evidence")
    historical = record["historicalReceipts"]
    require(isinstance(historical, list) and len(historical) == len(HISTORICAL))
    historical_ids = set()
    for receipt in historical:
        fields(receipt, {"run", "workflowConclusion", "kind", "visualProof"})
        run = receipt["run"]
        require(positive_id(run) and run in HISTORICAL and run not in historical_ids
                and run not in runs and receipt["workflowConclusion"] == "success"
                and receipt["kind"] == "historical-source-and-isolated-host", "invalid-interface-evidence")
        require(receipt["visualProof"] is False, "visual-not-run-only")
        historical_ids.add(run)
    require(historical_ids == HISTORICAL, "missing-or-duplicate-evidence")
    used_prs, used_history = set(), set()
    totals = {}
    for entries, allowed in ((record["cards"], PARENTS), (record["supplemental"], SUPPLEMENTAL)):
        require(isinstance(entries, list) and len(entries) == len(allowed))
        seen = set()
        for card in entries:
            fields(card, {"card", "interface", "visual"})
            key = card["card"]
            require(isinstance(key, str) and key in allowed and key not in seen)
            seen.add(key)
            interface = card["interface"]
            fields(interface, {"status", "receiptPrs", "historicalRunIds", "verifiedScope", "remaining"})
            expected_status, expect_prs, expect_history = EXPECTED[key]
            require(interface["status"] == expected_status, "invalid-interface-evidence")
            require(scope_text(interface["verifiedScope"]) and scope_text(interface["remaining"]))
            pr_refs, history_refs = interface["receiptPrs"], interface["historicalRunIds"]
            for refs, expected_ids, available in ((pr_refs, expect_prs, indexed),
                                                  (history_refs, expect_history, historical_ids)):
                require(isinstance(refs, list) and all(positive_id(x) and x in available for x in refs)
                        and len(refs) == len(set(refs)) and set(refs) == set(expected_ids),
                        "missing-or-duplicate-evidence")
            used_prs.update(pr_refs)
            used_history.update(history_refs)
            visual = card["visual"]
            fields(visual, {"status", "clientVersion", "plannedChecks", "reason"})
            require(visual["status"] == "not-run" and visual["clientVersion"] is None
                    and visual["reason"] == "requires-authorized-client-version-and-session",
                    "visual-not-run-only")
            planned = visual["plannedChecks"]
            require(isinstance(planned, list) and 0 < len(planned) <= len(CHECKS)
                    and all(isinstance(item, str) and item in CHECKS for item in planned)
                    and len(set(planned)) == len(planned))
            if key in PARENTS:
                totals[expected_status] = totals.get(expected_status, 0) + 1
        require(seen == allowed, "missing-or-duplicate-evidence")
    require(used_prs == indexed and used_history == historical_ids, "missing-or-duplicate-evidence")
    return {
        "structureValid": True,
        "scopedParentCards": len(PARENTS),
        "supplementalRecords": len(SUPPLEMENTAL),
        "uniqueMergedReceipts": len(indexed),
        "uniqueIsolatedHostReceipts": sum(x[2] == "isolated-host" for x in RECEIPTS.values()),
        "uniqueComponentReceipts": sum(x[2] == "component-only" for x in RECEIPTS.values()),
        "uniqueHistoricalReceipts": len(historical_ids),
        "interfaceNarrowParentCards": totals["verified-narrow"],
        "partialViewOnlyParentCards": totals["partial-view-only"],
        "componentOrHistoryParentCards": totals["component-history-only"] + totals["component-only"],
        "notOpenParentCards": totals["not-open"],
        "visualNotRunParentCards": len(PARENTS),
        "visualNotRunSupplementalRecords": len(SUPPLEMENTAL),
        "visualPassedCards": 0,
        "completeO031": False,
        "githubMetadataReverifiedByThisTool": False,
    }


def main(argv):
    if len(argv) != 1:
        print("usage: check-role-town-acceptance-ledger <explicit-local-json>", file=sys.stderr)
        return 2
    try:
        result = validate(read_explicit_regular(argv[0]))
    except Rejected as exc:
        print("check-role-town-acceptance-ledger: " + str(exc), file=sys.stderr)
        return 1
    except Exception:
        print("check-role-town-acceptance-ledger: unreadable-or-invalid", file=sys.stderr)
        return 1
    print(json.dumps(result, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
