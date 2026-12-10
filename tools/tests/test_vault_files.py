import base64
import os
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from tauri_shipping import ShipFailure
from vault_files import bytes_from_vault, file_from_vault

VARIABLE = "SAMPLE_FILE_BASE64"
CONTENTS = b"-----BEGIN PRIVATE KEY-----\nsample\n-----END PRIVATE KEY-----\n"
ENCODED = base64.b64encode(CONTENTS).decode()


class FileFromVaultTests(unittest.TestCase):
    def test_holds_the_decoded_bytes_readable_only_by_its_owner_while_the_block_runs(self):
        with mock.patch.dict(os.environ, {VARIABLE: ENCODED}, clear=True), file_from_vault(VARIABLE, ".p8") as path:
            self.assertEqual(path.read_bytes(), CONTENTS)
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)
            self.assertEqual(path.suffix, ".p8")
        self.assertFalse(path.exists())

    def test_removes_the_file_when_the_block_fails(self):
        with mock.patch.dict(os.environ, {VARIABLE: ENCODED}, clear=True):
            with self.assertRaises(RuntimeError):
                with file_from_vault(VARIABLE, ".p8") as path:
                    raise RuntimeError("the block failed")
        self.assertFalse(path.exists())


class BytesFromVaultTests(unittest.TestCase):
    def test_names_an_unset_variable(self):
        with mock.patch.dict(os.environ, {}, clear=True):
            with self.assertRaises(ShipFailure) as raised:
                bytes_from_vault(VARIABLE)
        self.assertIn(VARIABLE, str(raised.exception))
        self.assertIn("monkeys remember", str(raised.exception))

    def test_names_an_undecodable_variable_without_repeating_its_value(self):
        value = "not*base64*at*all"
        with mock.patch.dict(os.environ, {VARIABLE: value}, clear=True):
            with self.assertRaises(ShipFailure) as raised:
                bytes_from_vault(VARIABLE)
        self.assertIn(VARIABLE, str(raised.exception))
        self.assertNotIn(value, str(raised.exception))

    def test_reads_a_value_wrapped_across_lines(self):
        wrapped = "\n".join(ENCODED[index:index + 16] for index in range(0, len(ENCODED), 16)) + "\n"
        with mock.patch.dict(os.environ, {VARIABLE: wrapped}, clear=True):
            self.assertEqual(bytes_from_vault(VARIABLE), CONTENTS)


if __name__ == "__main__":
    unittest.main()
