"""Check that runtime-linux runs whenever something the runtime builds from changes.

    python3 -I ci/runtime/check-triggers.py

runtime-linux.yml's pull_request and push triggers each list paths. This
fails unless:
- the two lists are identical, so a change tested on a pull request is
  tested again on main;
- they hold the workspace manifest, the lock file, ci/runtime/** and the
  workflow itself;
- they hold `crates/<name>/**` for every workspace crate the runtime crates
  depend on, directly or not, for any kind of dependency (from
  `cargo metadata`, so a new path dependency cannot be missed);
- they hold `crates/syndeo-net/**`: the network process re-exports the
  runtime's address classifier, so the two share one reviewed
  implementation;
- `crates/syndeo-net/src/reach.rs` is still only that re-export, so there
  is no second classifier to drift from the one the runtime tests.

Standard library only; cargo must be on PATH.
"""

import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
WORKFLOW = ".github/workflows/runtime-linux.yml"
RUNTIME = ["syndeo-runtime", "syndeo-runtime-core", "syndeo-runtime-client", "syndeo-reach"]
ALWAYS = ["Cargo.toml", "Cargo.lock", "ci/runtime/**", WORKFLOW]
SHARED = ["crates/syndeo-net/**"]
REEXPORT = "pub use syndeo_reach::*;"


def trigger_paths(text, event):
    """The `paths:` list under `on: <event>:`."""
    m = re.search(
        r"^  " + event + r":\n(?:    [^\n]*\n)*?    paths:\n((?:      - [^\n]*\n)+)",
        text,
        re.M,
    )
    if not m:
        sys.exit(f"{WORKFLOW}: no paths list for {event}")
    return [line.strip()[2:].strip().strip('"') for line in m.group(1).splitlines()]


def workspace_closure():
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked", "--offline"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    packages = {p["name"]: p for p in json.loads(out)["packages"]}
    seen, todo = set(), list(RUNTIME)
    while todo:
        name = todo.pop()
        if name in seen:
            continue
        seen.add(name)
        for dep in packages[name]["dependencies"]:
            if dep.get("path") and dep["name"] in packages:
                todo.append(dep["name"])
    dirs = {}
    for name in seen:
        manifest = os.path.relpath(packages[name]["manifest_path"], ROOT)
        dirs[name] = os.path.dirname(manifest) + "/**"
    return dirs


def main():
    with open(os.path.join(ROOT, WORKFLOW)) as f:
        text = f.read()
    pr = trigger_paths(text, "pull_request")
    push = trigger_paths(text, "push")
    errors = []
    if pr != push:
        errors.append(f"the pull_request and push lists differ:\n  {pr}\n  {push}")
    closure = workspace_closure()
    for name, pattern in sorted(closure.items()):
        if pattern not in pr:
            errors.append(f"{pattern} ({name}, which the runtime builds from) is not watched")
    for pattern in ALWAYS + SHARED:
        if pattern not in pr:
            errors.append(f"{pattern} is not watched")
    with open(os.path.join(ROOT, "crates/syndeo-net/src/reach.rs")) as f:
        code = [
            line.strip()
            for line in f
            if line.strip() and not line.strip().startswith("//")
        ]
    if code != [REEXPORT]:
        errors.append(
            "crates/syndeo-net/src/reach.rs is no longer only `" + REEXPORT + "`: "
            "a second classifier would not be what the runtime tests"
        )
    if errors:
        for e in errors:
            print(f"check-triggers: {e}", file=sys.stderr)
        sys.exit(1)
    print(
        f"check-triggers: ok ({len(pr)} paths; runtime builds from "
        f"{', '.join(sorted(closure))})"
    )


if __name__ == "__main__":
    main()
