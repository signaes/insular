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
    for state_name, state in matrix["variants"].items():
        cell = f"{fixture_name}__{state_name}"
        merged = dict(props)
        merged["state"] = state
        (tests / f"{cell}.test.json").write_text(
            json.dumps({"props": merged, "js": False}, indent=2) + "\n"
        )
        cells.append(cell)
print("\n".join(cells))

expected_states = set(matrix["variants"])
expected_fixtures = set(matrix["fixtures"])
if not expected_states or not expected_fixtures:
    raise SystemExit("FAIL matrix declares no fixtures or states")
cells = sorted(c.split("__") for c in cells)
state_seen = {state for _, state in cells}
fixture_seen = {fixture for fixture, _ in cells}
if state_seen != expected_states or fixture_seen != expected_fixtures:
    raise SystemExit("FAIL matrix enumeration does not cover every declared state x fixture")
