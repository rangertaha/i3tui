#!/usr/bin/env python3
"""Publish i3tui's crates to crates.io, each after those it needs.

Versions already there are left out, so a run that stopped goes on where
it was. A new crate's first version needs an API token (`cargo login`);
trusted publishing only takes crates already there. crates.io takes five
new crates at once, then one every ten minutes: refused for that, this
waits and tries again.

    python3 scripts/publish_crates.py           # what would be published
    python3 scripts/publish_crates.py --go      # publish it
"""
import json
import subprocess
import sys
import time

from crate_names import get

RUNE = "vendor/rune/Cargo.toml"
WAIT = 10 * 60


def packages():
    """The crates to publish: name, version and manifest, in order."""
    def meta(*args):
        out = subprocess.run(
            ["cargo", "metadata", "--no-deps", "--format-version", "1", *args],
            check=True, capture_output=True, text=True,
        ).stdout
        return json.loads(out)["packages"]

    found = meta("--manifest-path", RUNE) + meta()
    left = {p["name"]: p for p in found if p.get("publish") != []}
    needs = {
        name: {
            d["name"] for d in p["dependencies"]
            if d["name"] in left and d["kind"] != "dev"
        }
        for name, p in left.items()
    }
    order = []
    while left:
        ready = sorted(n for n in left if not needs[n] & left.keys())
        if not ready:
            sys.exit(f"these need each other: {', '.join(sorted(left))}")
        order += [left.pop(name) for name in ready]
    return order


def is_there(name, version):
    status, _ = get(f"https://crates.io/api/v1/crates/{name}/{version}")
    # crates.io asks for at most one request a second.
    time.sleep(1)
    if status not in (200, 404):
        sys.exit(f"crates.io answered {status} for {name}")
    return status == 200


def publish(package):
    # Built from its packages already, by `make package-check`.
    command = ["cargo", "publish", "--no-verify", "--manifest-path", package["manifest_path"]]
    while True:
        done = subprocess.run(command, stderr=subprocess.PIPE, text=True)
        sys.stderr.write(done.stderr)
        if done.returncode == 0:
            return
        if "429" not in done.stderr:
            sys.exit(f"{package['name']} was not published")
        print(f"too many new crates: again in {WAIT // 60} minutes", flush=True)
        time.sleep(WAIT)


def main():
    go = "--go" in sys.argv[1:]
    for package in packages():
        name, version = package["name"], package["version"]
        if is_there(name, version):
            print(f"  {name} {version}: there already", flush=True)
        elif go:
            print(f"  {name} {version}: publishing", flush=True)
            publish(package)
        else:
            print(f"  {name} {version}: to publish", flush=True)


if __name__ == "__main__":
    main()
