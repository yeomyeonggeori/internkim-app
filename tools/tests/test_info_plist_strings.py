import json
import unittest
from pathlib import Path

STRING_CATALOG = Path(__file__).resolve().parents[2] / "src-tauri/gen/apple/internkim-tauri_iOS/InfoPlist.xcstrings"


class InfoPlistStringCatalogTest(unittest.TestCase):
    def test_every_permission_text_has_a_source_language_value(self) -> None:
        catalog = json.loads(STRING_CATALOG.read_text())
        source_language = catalog["sourceLanguage"]
        for key, entry in catalog["strings"].items():
            with self.subTest(key=key):
                value = entry.get("localizations", {}).get(source_language, {}).get("stringUnit", {}).get("value", "")
                self.assertTrue(value, f"{key} has no {source_language} value, so Xcode ships the key itself as the {source_language} text")
                self.assertNotEqual(value, key, f"{key} shows its own name as the {source_language} text")


if __name__ == "__main__":
    unittest.main()
