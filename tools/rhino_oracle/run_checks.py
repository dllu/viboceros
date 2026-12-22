"""Run historical Rhino regression inventories against the current usd-brep build."""

import argparse
import gzip
import json
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]


def current_commands(inventory):
    """Keep the archived command lists intact for report verification.

    Some native groups split a portable suite into several filtered runs.
    Prefer that complete native group, including its extra producer tests.
    """
    seen = set()
    for name, args in inventory:
        if name == "mixed-orders-portable":
            # This exercises a separate geometry crate, not a build variant.
            name = "mixed-orders-geometry"
        elif name == "clippy-portable":
            name = "clippy"
        elif name.endswith("-portable"):
            continue
        command = list(args)
        if command[0] == "cargo":
            if "--features" in command:
                i = command.index("--features")
                if command[i + 1] in ("native", "native-smlib"):
                    del command[i:i + 2]
            if "--all-features" in command:
                command.remove("--all-features")
        key = tuple(command)
        if key not in seen:
            seen.add(key)
            yield name, command


def run_checks(proof, inventory):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--resume", action="store_true")
    parser.add_argument("--rerun", action="append", default=[], metavar="CHECK")
    parser.add_argument("--list", action="store_true", help="print commands without running them")
    args = parser.parse_args()
    plan = dict(current_commands(inventory))
    if set(args.rerun) - plan.keys():
        parser.error("unknown check requested for rerun")
    if args.list:
        for name, command in plan.items():
            print(name, *command)
        return

    # Keep old releases' manifests, logs and source hashes together. A new run
    # cannot reproduce a portable build or update its qualification records.
    output = ROOT / "target" / "oracle-checks" / proof.name
    output.mkdir(parents=True, exist_ok=True)
    manifest = output / "checks.json"
    saved = json.loads(manifest.read_bytes()) if args.resume and manifest.exists() else []
    done = {row["name"]: row for row in saved}
    if len(saved) != len(done) or any(plan.get(k) != v["command"] for k, v in done.items()):
        raise ValueError("saved check inventory changed")
    for name, command in plan.items():
        if name not in args.rerun and done.get(name, {}).get("status") == 0:
            continue
        print("Checking", name, flush=True)
        start = time.monotonic()
        result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        (output / (name + ".log.gz")).write_bytes(gzip.compress(result.stdout, mtime=0))
        done[name] = dict(name=name, command=command, status=result.returncode,
                          seconds=time.monotonic() - start)
        manifest.write_text(json.dumps([done[k] for k in plan if k in done], indent=2) + "\n")
        if result.returncode:
            print(result.stdout.decode(errors="replace")[-6000:])
            raise SystemExit(result.returncode)
    print("Checks passed", manifest, flush=True)
