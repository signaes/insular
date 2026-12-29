#!/usr/bin/env python3
"""Write one insular test fixture per props x state matrix cell."""
import json
import pathlib

root = pathlib.Path(__file__).resolve().parent.parent
matrix = json.loads((root / "matrix.json").read_text())
component = matrix["component"]
tests = root / "components" / "tests" / component
tests.mkdir(parents=True, exist_ok=True)
for stale in tests.glob("*.test.json"):
    stale.unlink()
cells = []
for fixture_name, props in matrix["fixtures"].items():
    for state_name, state in matrix["states"].items():
        cell = f"{fixture_name}__{state_name}"
        merged = dict(props)
        merged["state"] = state
        (tests / f"{cell}.test.json").write_text(
            json.dumps({"props": merged, "js": False}, indent=2) + "\n"
        )
        cells.append(cell)
print("\n".join(cells))
