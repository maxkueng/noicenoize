#!/usr/bin/env python3
"""Writes the license notices of every crate that ends up in a binary, for
distribution next to it.

Usage: third-party-licenses.py OUT [PACKAGE]

PACKAGE is `noicenoize` (the desktop program, the default) or
`noicenoize-android` (the Android app's native library)."""
import json
import pathlib
import re
import subprocess
import sys

# The binaries that are distributed: the platform each is built for, and
# what else there is to say about what it contains.
BINARIES = {
    "noicenoize": (
        "x86_64-unknown-linux-gnu",
        "libasound (ALSA, LGPL-2.1) is linked dynamically from the host system\n"
        "and is not distributed with NoiceNoize.\n",
    ),
    "noicenoize-android": (
        "aarch64-linux-android",
        "The Android app also contains the AndroidX and Kotlin libraries, which\n"
        "are licensed under the Apache License 2.0:\n"
        "https://www.apache.org/licenses/LICENSE-2.0\n",
    ),
}

NAME = re.compile(r"(licen[cs]e|copying|notice|copyright|^ofl|^ufl)", re.I)
TEXT_SUFFIXES = {"", ".txt", ".md", ".mit", ".apache", ".apache2", ".bsd", ".zlib"}


def license_files(root: pathlib.Path):
    found = []
    for path in sorted(root.rglob("*")):
        rel = path.relative_to(root)
        if not path.is_file() or len(rel.parts) > 2 or path.stat().st_size > 200_000:
            continue
        if path.suffix.lower() not in TEXT_SUFFIXES:
            continue
        in_fonts = len(rel.parts) == 2 and rel.parts[0] == "fonts" and path.suffix == ".txt"
        if NAME.search(path.name) or in_fonts:
            found.append(path)
    return found


def main(out: str, package: str = "noicenoize"):
    platform, also = BINARIES[package]
    meta = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--format-version", "1", "--locked",
             "--filter-platform", platform]
        )
    )
    packages = {p["id"]: p for p in meta["packages"]}
    deps = {n["id"]: n["dependencies"] for n in meta["resolve"]["nodes"]}
    ours = set(meta["workspace_members"])
    root = next(i for i in ours if packages[i]["name"] == package)

    # Everything the binary's package depends on, directly or not.
    reached, todo = set(), [root]
    while todo:
        for dep in deps[todo.pop()]:
            if dep not in reached:
                reached.add(dep)
                todo.append(dep)
    used = sorted(
        (packages[i] for i in reached - ours),
        key=lambda p: (p["name"], p["version"]),
    )

    parts = [
        "NoiceNoize is MIT licensed. It is built from the Rust crates below,\n"
        "whose license notices are reproduced here as their licenses require.\n"
        "Where a crate offers a choice of licenses (\"A OR B\"), NoiceNoize uses\n"
        "it under a permissive option.\n\n" + also
    ]
    first_seen = {}
    for p in used:
        header = f"{p['name']} {p['version']}\nLicense: {p.get('license') or 'see files'}\n"
        if p.get("authors"):
            header += f"Authors: {', '.join(p['authors'])}\n"
        if p.get("repository"):
            header += f"Source: {p['repository']}\n"
        texts = []
        for f in license_files(pathlib.Path(p["manifest_path"]).parent):
            body = f.read_text(errors="replace").strip()
            key = " ".join(body.split())
            if key in first_seen:
                texts.append(f"--- {f.name} ---\n(identical to {first_seen[key]} above)\n")
            else:
                first_seen[key] = f"{f.name} of {p['name']} {p['version']}"
                texts.append(f"--- {f.name} ---\n{body}\n")
        if not texts:
            texts.append(
                "(the crate ships no license file; the standard texts of the licenses\n"
                "named above are reproduced elsewhere in this file)\n"
            )
        parts.append("=" * 78 + "\n" + header + "\n" + "\n".join(texts))

    pathlib.Path(out).write_text("\n".join(parts))
    print(f"{out}: {len(used)} crates")


if __name__ == "__main__":
    main(*sys.argv[1:3])
