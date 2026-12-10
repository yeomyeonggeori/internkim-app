import base64
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from mac_signing_keychain import CERTIFICATE_PASSWORD_VARIABLE, CERTIFICATE_VARIABLE, developer_id_keychain
from tauri_shipping import ShipFailure

OPENSSL = "/usr/bin/openssl"
SECURITY = "/usr/bin/security"
CERTIFICATE_PASSWORD = "sample-p12-password"


def user_search_list() -> list[str]:
    listed = subprocess.run([SECURITY, "list-keychains", "-d", "user"], capture_output=True, text=True, check=True).stdout
    return [line.strip().strip('"') for line in listed.splitlines() if line.strip()]


def identities_in(keychain: Path) -> list[str]:
    listed = subprocess.run([SECURITY, "find-identity", str(keychain)], capture_output=True, text=True, check=True).stdout
    return [line for line in listed.splitlines() if line.strip().startswith("1)")]


def sample_p12(directory: Path, password: str) -> bytes:
    key = directory / "sample.key"
    certificate = directory / "sample.crt"
    p12 = directory / "sample.p12"
    subprocess.run([
        OPENSSL, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
        "-subj", "/CN=Sample Signing Identity", "-keyout", str(key), "-out", str(certificate),
    ], capture_output=True, check=True)
    subprocess.run([
        OPENSSL, "pkcs12", "-export", "-inkey", str(key), "-in", str(certificate),
        "-out", str(p12), "-passout", f"pass:{password}",
    ], capture_output=True, check=True)
    return p12.read_bytes()


@unittest.skipUnless(sys.platform == "darwin", "the keychain is macOS's")
class DeveloperIdKeychainTests(unittest.TestCase):
    def setUp(self) -> None:
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.scratch = Path(directory.name)
        encoded = base64.b64encode(sample_p12(self.scratch, CERTIFICATE_PASSWORD)).decode()
        environment = mock.patch.dict(os.environ, {CERTIFICATE_VARIABLE: encoded, CERTIFICATE_PASSWORD_VARIABLE: CERTIFICATE_PASSWORD})
        environment.start()
        self.addCleanup(environment.stop)
        self.search_list_before = user_search_list()

    def test_holds_the_identity_on_the_search_list_only_while_the_block_runs(self) -> None:
        with developer_id_keychain(self.scratch) as keychain:
            self.assertTrue(keychain.is_file())
            self.assertIn(str(keychain), user_search_list())
            self.assertEqual(len(identities_in(keychain)), 1)
        self.assertFalse(keychain.exists())
        self.assertEqual(user_search_list(), self.search_list_before)

    def test_removes_the_keychain_when_the_block_fails(self) -> None:
        with self.assertRaises(RuntimeError):
            with developer_id_keychain(self.scratch) as keychain:
                raise RuntimeError("the block failed")
        self.assertFalse(keychain.exists())
        self.assertEqual(user_search_list(), self.search_list_before)

    def test_refuses_a_wrong_password_without_repeating_it(self) -> None:
        wrong_password = "wrong-sample-password"
        with mock.patch.dict(os.environ, {CERTIFICATE_PASSWORD_VARIABLE: wrong_password}):
            with self.assertRaises(ShipFailure) as raised:
                with developer_id_keychain(self.scratch):
                    self.fail("the block ran with a certificate that did not open")
        self.assertNotIn(wrong_password, str(raised.exception))
        self.assertEqual(user_search_list(), self.search_list_before)
        self.assertEqual(list(self.scratch.glob("*.keychain*")), [])

    def test_names_an_unset_password(self) -> None:
        with mock.patch.dict(os.environ):
            del os.environ[CERTIFICATE_PASSWORD_VARIABLE]
            with self.assertRaises(ShipFailure) as raised:
                with developer_id_keychain(self.scratch):
                    self.fail("the block ran without a certificate password")
        self.assertIn(CERTIFICATE_PASSWORD_VARIABLE, str(raised.exception))
        self.assertEqual(user_search_list(), self.search_list_before)


if __name__ == "__main__":
    unittest.main()
