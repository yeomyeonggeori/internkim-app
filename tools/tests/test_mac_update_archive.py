import os
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from mac_update_archive import UPDATER_KEY_PASSWORD_VARIABLE, UPDATER_KEY_VARIABLE, refuse_a_missing_updater_key
from tauri_shipping import ShipFailure

SAMPLE_KEY = "dW50cnVzdGVkIGNvbW1lbnQ6IHNhbXBsZSBrZXk="


class RefuseAMissingUpdaterKeyTests(unittest.TestCase):
    def test_names_an_unset_key(self) -> None:
        with mock.patch.dict(os.environ, {UPDATER_KEY_PASSWORD_VARIABLE: ""}, clear=True):
            with self.assertRaises(ShipFailure) as raised:
                refuse_a_missing_updater_key()
        self.assertIn(UPDATER_KEY_VARIABLE, str(raised.exception))
        self.assertNotIn(UPDATER_KEY_PASSWORD_VARIABLE, str(raised.exception))
        self.assertIn("monkeys run", str(raised.exception))

    def test_names_an_empty_key(self) -> None:
        with mock.patch.dict(os.environ, {UPDATER_KEY_VARIABLE: " ", UPDATER_KEY_PASSWORD_VARIABLE: ""}, clear=True):
            with self.assertRaises(ShipFailure) as raised:
                refuse_a_missing_updater_key()
        self.assertIn(UPDATER_KEY_VARIABLE, str(raised.exception))

    def test_accepts_a_key_with_an_empty_password(self) -> None:
        with mock.patch.dict(os.environ, {UPDATER_KEY_VARIABLE: SAMPLE_KEY, UPDATER_KEY_PASSWORD_VARIABLE: ""}, clear=True):
            refuse_a_missing_updater_key()


if __name__ == "__main__":
    unittest.main()
