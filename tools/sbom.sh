#!/usr/bin/env bash
# Inventory packaged Rust code, including native dependencies of the Python extension.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo cyclonedx --all-features --target all --format json --spec-version 1.6
for file in utilnet.cdx.json python/utilnet-python.cdx.json; do
    test -s "$file"
done
# Cargo package ids contain the absolute checkout location. Normalize every reference together.
python3 - <<'PY'
import json
from pathlib import Path

root = Path.cwd().as_uri()
for path in map(Path, ("utilnet.cdx.json", "python/utilnet-python.cdx.json")):
    text = path.read_text().replace(root, "file:///workspace/utilnet")
    bom = json.loads(text)
    refs = {item["bom-ref"] for item in [bom["metadata"]["component"], *bom["components"]]}
    for edge in bom["dependencies"]:
        if not {edge["ref"], *edge.get("dependsOn", [])} <= refs:
            raise SystemExit(f"Unresolved dependency in {path}")
    path.write_text(text)
PY
