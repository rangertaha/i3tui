#!/usr/bin/env python3
"""Check every crate we publish has a name crates.io will take.

A name is fine when nobody has it yet, or when it's ours already. It
fails when someone else owns it, or when crates.io's rules refuse it.
crates.io treats `-` and `_` as the same and ignores case, so
`i3tui_app` is taken if `I3tui-App` is.

    python3 scripts/crate_names.py            # check against crates.io
    python3 scripts/crate_names.py --offline  # only the naming rules
"""
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request

# crates.io asks API clients to say who they are.
AGENT = "i3tui-crate-names (+https://github.com/rangertaha/i3tui)"
# The crates.io logins allowed to own our crates. Set CRATES_OWNERS to
# a comma list to change it.
OWNERS = {o for o in os.environ.get("CRATES_OWNERS", "rangertaha").split(",") if o}
# crates.io's rules: ASCII, starts with a letter, letters, digits, `-`
# and `_`, at most 64 characters.
RULE = re.compile(r"^[A-Za-z][A-Za-z0-9_-]{0,63}$")
# Names crates.io keeps for itself or that Windows can't use as files.
RESERVED = {
    "alloc", "core", "proc_macro", "std", "test",
    "con", "prn", "aux", "nul",
    *(f"com{i}" for i in range(10)),
    *(f"lpt{i}" for i in range(10)),
}


def published():
    """The names of workspace crates that publish to crates.io."""
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        check=True, capture_output=True, text=True,
    ).stdout
    meta = json.loads(out)
    # `publish = false` comes through as an empty list.
    return sorted(p["name"] for p in meta["packages"] if p.get("publish") != [])


def rule_problem(name):
    if not RULE.match(name):
        return "only ASCII letters, digits, - and _, starting with a letter, 64 at most"
    if name.lower().replace("-", "_") in RESERVED:
        return "crates.io keeps this name"
    return None


def get(url):
    req = urllib.request.Request(url, headers={"User-Agent": AGENT})
    try:
        with urllib.request.urlopen(req, timeout=20) as res:
            return res.status, json.load(res)
    except urllib.error.HTTPError as err:
        return err.code, None


def lookup(name):
    """'free', ('ours', canonical) or ('theirs', canonical, owners)."""
    status, body = get(f"https://crates.io/api/v1/crates/{name}")
    if status == 404:
        return ("free",)
    if status != 200 or body is None:
        raise RuntimeError(f"crates.io answered {status} for {name}")
    canonical = body["crate"]["name"]
    status, body = get(f"https://crates.io/api/v1/crates/{canonical}/owners")
    if status != 200 or body is None:
        raise RuntimeError(f"crates.io answered {status} for {canonical}'s owners")
    owners = {u["login"] for u in body["users"]}
    if owners & OWNERS:
        return ("ours", canonical)
    return ("theirs", canonical, sorted(owners))


def main():
    offline = "--offline" in sys.argv[1:]
    names = published()
    bad = 0
    for name in names:
        problem = rule_problem(name)
        if problem:
            print(f"  {name}: {problem}")
            bad += 1
            continue
        if offline:
            print(f"  {name}: fits the rules")
            continue
        try:
            found = lookup(name)
        except (RuntimeError, urllib.error.URLError, TimeoutError) as err:
            print(f"  {name}: couldn't check, {err}")
            bad += 1
            continue
        if found[0] == "free":
            print(f"  {name}: free")
        elif found[0] == "ours":
            same = "" if found[1] == name else f" (as {found[1]})"
            print(f"  {name}: ours{same}")
        else:
            print(f"  {name}: taken as {found[1]} by {', '.join(found[2])}")
            bad += 1
        # crates.io asks for at most one request a second.
        time.sleep(1)
    if bad:
        print(f"{bad} of {len(names)} names can't be used")
        sys.exit(1)
    print(f"all {len(names)} names can be used")


if __name__ == "__main__":
    main()
