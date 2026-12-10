import base64
import os
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from apple_api_key import api_key_environment, api_key_identity, private_key_text
from tauri_shipping import ShipFailure

PRIVATE_KEY = b"-----BEGIN PRIVATE KEY-----\nsample\n-----END PRIVATE KEY-----\n"
KEY_VARIABLES = {
    "APPLE_API_KEY": "SAMPLEKEY1",
    "APPLE_API_ISSUER": "00000000-0000-0000-0000-000000000000",
    "APPLE_API_KEY_P8_BASE64": base64.b64encode(PRIVATE_KEY).decode(),
}


class ApiKeyEnvironmentTests(unittest.TestCase):
    def test_hands_children_a_path_to_the_key_and_never_the_encoded_key(self):
        with mock.patch.dict(os.environ, KEY_VARIABLES, clear=True), api_key_environment("signs the upload") as environment:
            key_path = Path(environment["APPLE_API_KEY_PATH"])
            self.assertEqual(key_path.read_bytes(), PRIVATE_KEY)
            self.assertNotIn("APPLE_API_KEY_P8_BASE64", environment)
            self.assertEqual(environment["APPLE_API_KEY"], KEY_VARIABLES["APPLE_API_KEY"])
            self.assertEqual(environment["APPLE_API_ISSUER"], KEY_VARIABLES["APPLE_API_ISSUER"])
        self.assertFalse(key_path.exists())

    def test_names_every_missing_variable_at_once(self):
        with mock.patch.dict(os.environ, {}, clear=True):
            with self.assertRaises(ShipFailure) as raised:
                with api_key_environment("signs the upload"):
                    self.fail("the block ran without a key")
        message = str(raised.exception)
        for name in KEY_VARIABLES:
            self.assertIn(name, message)
        self.assertIn("signs the upload", message)


class RequestTokenKeyTests(unittest.TestCase):
    def test_reads_the_identity_and_the_key_text(self):
        with mock.patch.dict(os.environ, KEY_VARIABLES, clear=True):
            self.assertEqual(api_key_identity(), (KEY_VARIABLES["APPLE_API_KEY"], KEY_VARIABLES["APPLE_API_ISSUER"]))
            self.assertEqual(private_key_text(), PRIVATE_KEY.decode())

    def test_refuses_without_the_key(self):
        with mock.patch.dict(os.environ, {"APPLE_API_KEY": "SAMPLEKEY1"}, clear=True):
            with self.assertRaises(ShipFailure) as raised:
                api_key_identity()
        self.assertIn("APPLE_API_ISSUER, APPLE_API_KEY_P8_BASE64", str(raised.exception))


if __name__ == "__main__":
    unittest.main()
