"""Prepare the pinned cargo-audit release with only four un-yanked lock updates."""
import hashlib
from pathlib import Path
import re
import sys
import tarfile

ARCHIVE_SHA = "956f85aedfb64db887ec38466f982fc2b1ae55de726d4a12f2fddd5b812c6446"
LOCK_SHA = "de8f907004200995439a9ebe170713799a832cd7fc9c2a8f380f5a47be720dc4"
UPDATES = {
    "serde": ("1.0.229", "1.0.230", "8437a8b4601ee770ce0c773480d21c760ee62f8fd64acfa662c4ab70a984f7a9"),
    "serde_core": ("1.0.229", "1.0.230", "10d1b8f4d9b0d838d1d99669695e4f1624eee663c864b8082bf19e9ee97d9d28"),
    "serde_derive": ("1.0.229", "1.0.230", "b0ae7ca74a3d1f19b1f0505dd53c9be96d8f4b54175516764124da7422cfb85e"),
    "pin-project-lite": ("0.2.17", "0.2.19", "f120c8d5021b34abd2f2ffd7ee96687cbcd6c54a3e68d86b6169f4a5cd480ffe")
}

def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()

def prepare(archive: Path, parent: Path) -> None:
    if sha(archive.read_bytes()) != ARCHIVE_SHA:
        raise ValueError("Unexpected cargo-audit archive SHA256")
    target = parent / "cargo-audit-0.23.0"
    if target.exists():
        raise ValueError("Refusing to overwrite the auditor source")
    with tarfile.open(archive, "r:gz") as tar:
        tar.extractall(parent, filter="data")
    lock = target / "Cargo.lock"
    raw = lock.read_bytes()
    if sha(raw) != LOCK_SHA:
        raise ValueError("Unexpected upstream lock SHA256")
    text = raw.decode("utf-8")
    for name, (old, new, checksum) in UPDATES.items():
        pattern = (r'(\[\[package\]\]\nname = "' + re.escape(name) +
                   r'"\nversion = ")' + re.escape(old) +
                   r'("\nsource = "registry\+https://github\.com/rust-lang/crates\.io-index"\nchecksum = ")[a-f0-9]{64}(")')
        text, count = re.subn(pattern, lambda m: m[1] + new + m[2] + checksum + m[3], text)
        if count != 1:
            raise ValueError(f"Unexpected dependency record: {name}")
        print(f"cargo-audit lock: {name} {old} -> {new}")
    lock.write_bytes(text.encode("utf-8"))
    print("cargo-audit candidate lock SHA256:", sha(lock.read_bytes()))

if __name__ == "__main__":
    prepare(Path(sys.argv[1]), Path(sys.argv[2]))
