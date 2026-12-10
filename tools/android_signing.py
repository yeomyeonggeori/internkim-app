"""The Android upload key, which `monkeys run` supplies from the vault.

`.monkeys` names the four variables: the keystore file itself, base64, its
password, the key alias and the key password. The Gradle build reads them from
the environment, with `ANDROID_KEYSTORE_PATH` pointing at a private copy of the
keystore that lasts as long as the build needs it.
"""

import contextlib
import os
from collections.abc import Iterator
from pathlib import Path

from tauri_shipping import ShipFailure, run
from vault_files import file_from_vault

KEYSTORE_VARIABLE = "ANDROID_KEYSTORE_BASE64"
KEYSTORE_PASSWORD_VARIABLE = "ANDROID_KEYSTORE_PASSWORD"
KEY_ALIAS_VARIABLE = "ANDROID_KEY_ALIAS"
KEY_PASSWORD_VARIABLE = "ANDROID_KEY_PASSWORD"
KEYSTORE_PATH_VARIABLE = "ANDROID_KEYSTORE_PATH"
UPLOAD_KEY_VARIABLES = (KEYSTORE_VARIABLE, KEYSTORE_PASSWORD_VARIABLE, KEY_ALIAS_VARIABLE, KEY_PASSWORD_VARIABLE)
VERIFIED_LINE = "jar verified."


def refuse_a_missing_upload_key() -> None:
    missing = [name for name in UPLOAD_KEY_VARIABLES if not os.environ.get(name, "").strip()]
    if missing:
        raise ShipFailure(
            f"set {', '.join(missing)}: the Android upload key signs the bundle. "
            "`monkeys run <tool>` supplies them from the vault"
        )


@contextlib.contextmanager
def signing_environment() -> Iterator[dict[str, str]]:
    refuse_a_missing_upload_key()
    with file_from_vault(KEYSTORE_VARIABLE, ".keystore") as keystore:
        environment = {name: value for name, value in os.environ.items() if name != KEYSTORE_VARIABLE}
        environment[KEYSTORE_PATH_VARIABLE] = str(keystore)
        yield environment


def refuse_an_unsigned_bundle(bundle: Path, scratch: Path) -> None:
    output = run(["jarsigner", "-verify", str(bundle)], scratch)
    if VERIFIED_LINE not in output.splitlines():
        raise ShipFailure(f"{bundle} is not signed, so it was not kept:\n{output.strip()}")
