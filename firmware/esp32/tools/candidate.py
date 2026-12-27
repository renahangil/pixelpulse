#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Stage and verify a build-only CIY1 candidate. Never access serial hardware."""
import argparse
import hashlib
import json
import re
import shutil
from pathlib import Path

IMAGES = ("firmware.bin", "bootloader.bin", "partitions.bin")
METADATA = "build.json"
MANIFEST = "SHA256SUMS"
TARGET = "ciy1-verification"
PURPOSES = {TARGET: "verification-only; no upload",
            "ciy1-telemetry": "telemetry-receiver-only; no upload",
            "ciy1-main": "lcd-main-build-only; no upload"}


def digest(path):
    if not path.is_file() or path.is_symlink() or path.stat().st_size == 0:
        raise ValueError(f"Missing, empty or non-regular candidate file: {path.name}")
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def check_metadata(meta):
    for key in ("checkout_sha", "source_sha"):
        if not re.fullmatch(r"[0-9a-f]{40}", meta.get(key, "")):
            raise ValueError(f"Invalid {key}")
    for key in ("run_id", "run_attempt"):
        if not re.fullmatch(r"[1-9][0-9]*", meta.get(key, "")):
            raise ValueError(f"Invalid {key}")
    if meta.get("target") not in PURPOSES or meta.get("purpose") != PURPOSES[meta["target"]]:
        raise ValueError("Unexpected candidate target or purpose")


def stage(build_dir, destination, checkout_sha, source_sha, run_id, run_attempt, target=TARGET):
    if target not in PURPOSES:
        raise ValueError("Unexpected candidate target")
    meta = {"schema": 1, "target": target, "purpose": PURPOSES[target],
            "checkout_sha": checkout_sha, "source_sha": source_sha,
            "run_id": run_id, "run_attempt": run_attempt,
            "platformio_core": "6.2.0", "platform": "espressif32@6.9.0"}
    check_metadata(meta)
    for name in IMAGES:
        digest(build_dir / name)
    destination.mkdir(parents=True, exist_ok=False)
    for name in IMAGES:
        shutil.copyfile(build_dir / name, destination / name)
    meta["images"] = {name: {"bytes": (destination / name).stat().st_size,
                              "sha256": digest(destination / name)} for name in IMAGES}
    (destination / METADATA).write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    manifest = "".join(f"{digest(destination / name)}  {name}\n" for name in (*IMAGES, METADATA))
    (destination / MANIFEST).write_text(manifest, encoding="ascii")
    verify(destination)


def verify(destination):
    expected = {*IMAGES, METADATA, MANIFEST}
    if {p.name for p in destination.iterdir()} != expected:
        raise ValueError("Unexpected or missing candidate files")
    manifest_path = destination / MANIFEST
    digest(manifest_path)
    manifest = manifest_path.read_text(encoding="ascii")
    actual = "".join(f"{digest(destination / name)}  {name}\n" for name in (*IMAGES, METADATA))
    if manifest != actual:
        raise ValueError("Candidate SHA-256 mismatch")
    meta = json.loads((destination / METADATA).read_text(encoding="utf-8"))
    check_metadata(meta)
    if meta.get("schema") != 1 or meta.get("images") != {
        name: {"bytes": (destination / name).stat().st_size,
               "sha256": digest(destination / name)} for name in IMAGES
    }:
        raise ValueError("Candidate metadata mismatch")
    print(f"Verified {meta['target']} candidate; source {meta['source_sha']}; run {meta['run_id']}")
    print(manifest, end="")
    return meta


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    make = sub.add_parser("stage")
    make.add_argument("build_dir", type=Path)
    make.add_argument("destination", type=Path)
    for field in ("checkout-sha", "source-sha", "run-id", "run-attempt"):
        make.add_argument(f"--{field}", required=True)
    make.add_argument("--target", choices=PURPOSES, default=TARGET)
    check = sub.add_parser("verify")
    check.add_argument("destination", type=Path)
    a = parser.parse_args()
    if a.command == "stage":
        stage(a.build_dir, a.destination, a.checkout_sha, a.source_sha, a.run_id, a.run_attempt, a.target)
    else:
        verify(a.destination)


if __name__ == "__main__":
    main()
