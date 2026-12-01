#!/usr/bin/env python3
"""Recompute the primary Panache study table; does not launch a model."""

from collections import Counter, defaultdict
import csv
from pathlib import Path
import sys


def main(path):
    with path.open(encoding="utf-8", newline="") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    pairs = defaultdict(dict)
    for row in rows:
        key = (row["fixture"], row["model"])
        arm = row["arm"]
        if arm not in {"base", "fewshot"} or arm in pairs[key]:
            raise ValueError(f"invalid or duplicate arm: {key!r} {arm!r}")
        if row["pass"] not in {"True", "False"}:
            raise ValueError(f"invalid result: {key!r} {arm!r}")
        pairs[key][arm] = row["pass"] == "True"
    if len(rows) != 32 or len(pairs) != 16:
        raise ValueError("the primary study must contain 32 rows and 16 pairs")
    outcomes = Counter()
    for pair in pairs.values():
        if pair.keys() != {"base", "fewshot"}:
            raise ValueError("the primary study includes incomplete pairs")
        outcomes[(pair["base"], pair["fewshot"])] += 1

    print("arm\tpass\ttotal\tcalls\tmcp_sdk_response_bytes")
    for arm in ("base", "fewshot"):
        arm_rows = [r for r in rows if r["arm"] == arm]
        print(
            arm,
            sum(r["pass"] == "True" for r in arm_rows),
            len(arm_rows),
            sum(int(r["calls"]) for r in arm_rows),
            sum(int(r["mcp_sdk_response_bytes"]) for r in arm_rows),
            sep="\t",
        )
    for label, result in (
        ("both_pass", (True, True)),
        ("improved", (False, True)),
        ("regressed", (True, False)),
        ("both_fail", (False, False)),
    ):
        print(f"{label}: {outcomes[result]}")


if __name__ == "__main__":
    default = Path(__file__).with_name("primary-results.tsv")
    main(Path(sys.argv[1]) if len(sys.argv) == 2 else default)
