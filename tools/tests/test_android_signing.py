import base64
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from android_signing import refuse_an_unsigned_bundle, signing_environment
from tauri_shipping import ShipFailure

KEYSTORE = b"sample keystore bytes"
UPLOAD_KEY_VARIABLES = {
    "ANDROID_KEYSTORE_BASE64": base64.b64encode(KEYSTORE).decode(),
    "ANDROID_KEYSTORE_PASSWORD": "sample-store-password",
    "ANDROID_KEY_ALIAS": "sample",
    "ANDROID_KEY_PASSWORD": "sample-key-password",
}
SAMPLE_PASSWORD = "sample-password"
SAMPLE_ALIAS = "sample"
JAR_TOOLS_PRESENT = bool(shutil.which("jarsigner") and shutil.which("keytool"))


class SigningEnvironmentTests(unittest.TestCase):
    def test_names_every_missing_variable_at_once(self) -> None:
        with mock.patch.dict(os.environ, {}, clear=True):
            with self.assertRaises(ShipFailure) as raised:
                with signing_environment():
                    self.fail("the block ran without an upload key")
        message = str(raised.exception)
        for name in UPLOAD_KEY_VARIABLES:
            self.assertIn(name, message)

    def test_hands_the_build_a_path_to_the_keystore_and_never_the_encoded_keystore(self) -> None:
        with mock.patch.dict(os.environ, UPLOAD_KEY_VARIABLES, clear=True), signing_environment() as environment:
            keystore_path = Path(environment["ANDROID_KEYSTORE_PATH"])
            self.assertEqual(keystore_path.read_bytes(), KEYSTORE)
            self.assertNotIn("ANDROID_KEYSTORE_BASE64", environment)
            self.assertEqual(environment["ANDROID_KEY_ALIAS"], UPLOAD_KEY_VARIABLES["ANDROID_KEY_ALIAS"])
        self.assertFalse(keystore_path.exists())


@unittest.skipUnless(JAR_TOOLS_PRESENT, "jarsigner and keytool come with a JDK")
class UnsignedBundleTests(unittest.TestCase):
    def setUp(self) -> None:
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.scratch = Path(directory.name)
        self.bundle = self.scratch / "sample.aab"
        with zipfile.ZipFile(self.bundle, "w") as archive:
            archive.writestr("base/manifest/AndroidManifest.xml", "sample")

    def sign(self, bundle: Path) -> None:
        keystore = self.scratch / "sample.keystore"
        subprocess.run([
            "keytool", "-genkeypair", "-keystore", str(keystore), "-storepass", SAMPLE_PASSWORD,
            "-keypass", SAMPLE_PASSWORD, "-alias", SAMPLE_ALIAS, "-keyalg", "RSA", "-keysize", "2048",
            "-validity", "1", "-dname", "CN=sample", "-noprompt",
        ], check=True, capture_output=True)
        subprocess.run([
            "jarsigner", "-keystore", str(keystore), "-storepass", SAMPLE_PASSWORD,
            "-keypass", SAMPLE_PASSWORD, str(bundle), SAMPLE_ALIAS,
        ], check=True, capture_output=True)

    def test_refuses_an_unsigned_bundle(self) -> None:
        with self.assertRaises(ShipFailure) as raised:
            refuse_an_unsigned_bundle(self.bundle, self.scratch)
        self.assertIn("is not signed", str(raised.exception))

    def test_keeps_a_signed_bundle(self) -> None:
        self.sign(self.bundle)
        refuse_an_unsigned_bundle(self.bundle, self.scratch)


if __name__ == "__main__":
    unittest.main()
