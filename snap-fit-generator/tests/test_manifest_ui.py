"""Check that every ribbon entry can be drawn by SolidCraft's plugin dialog."""

import json
import unittest
from pathlib import Path


MANIFEST = Path(__file__).resolve().parents[1] / "plugin.json"
SUPPORTED_SELECTION_TYPES = {
    "profile", "edge", "face", "body", "sketch_point", "sketch_curve"
}


class ManifestUiTest(unittest.TestCase):
    def test_snap_fit_exposes_cut_height_for_auto_split(self):
        manifest = json.loads(MANIFEST.read_text())
        entry = next(e for e in manifest["runtime"]["entries"] if e["name"] == "snap-fit")
        field = entry["input_schema"]["properties"]["split_height_pct"]
        self.assertEqual(field["type"], "number")
        self.assertEqual(field["default"], 50.0)
        self.assertEqual(field["minimum"], 1.0)
        self.assertEqual(field["maximum"], 99.0)

    def test_ribbon_selection_fields_use_supported_geometry_types(self):
        manifest = json.loads(MANIFEST.read_text())
        for entry in manifest["runtime"]["entries"]:
            if not any(slot["kind"] == "ribbon" for slot in entry["slots"]):
                continue
            with self.subTest(entry=entry["name"]):
                target = entry["input_schema"]["properties"]["targets"]
                selection = target["x-solidcraft-selection"]
                self.assertEqual(selection["version"], 1)
                self.assertEqual(target["items"], {"type": "object"})
                self.assertTrue(selection["accept"])
                self.assertFalse(set(selection["accept"]) - SUPPORTED_SELECTION_TYPES)


if __name__ == "__main__":
    unittest.main()
