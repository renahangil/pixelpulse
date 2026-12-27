"""Reproduce the narrowly scoped upstream esp32_smartdisplay 2.1.1 const fix."""
import json
from pathlib import Path
import sys

OLD = b'static char *TAG = "io_expander";'
NEW = b'static const char *TAG = "io_expander";'

def patch(package: Path) -> None:
    manifest = json.loads((package / "library.json").read_text(encoding="utf-8"))
    if manifest["name"] != "esp32_smartdisplay" or manifest["version"] != "2.1.1":
        raise ValueError("Unexpected smartdisplay package; review the patch")
    source = package / "src" / "esp_io_expander.c"
    original = source.read_bytes()
    if original.count(OLD) == 1 and NEW not in original:
        source.write_bytes(original.replace(OLD, NEW, 1))
    elif original.count(NEW) != 1 or OLD in original:
        raise ValueError("Unexpected smartdisplay source; review the patch")
    print("smartdisplay 2.1.1: const log tag verified")

if __name__ == "__main__":
    patch(Path(sys.argv[1]))
