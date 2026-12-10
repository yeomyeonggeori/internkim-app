"""A throwaway keychain holding the Developer ID certificate from the vault.

`monkeys run` supplies the certificate with its private key as a base64 `.p12`
and the password that opens it. The keychain is made under the tool's scratch
directory with a random password, holds only that identity, lets `codesign`
use its key without asking, and joins the user's keychain search list while
the block runs. Afterwards the search list is put back exactly as it was and
the keychain is deleted, so the identity never stays on the machine.
"""

import contextlib
import os
import secrets
from collections.abc import Iterator
from pathlib import Path

from tauri_shipping import ShipFailure, run
from vault_files import file_from_vault

CERTIFICATE_VARIABLE = "MACOS_DEVELOPER_ID_P12_BASE64"
CERTIFICATE_PASSWORD_VARIABLE = "MACOS_DEVELOPER_ID_P12_PASSWORD"
SECURITY = "/usr/bin/security"
CODESIGN = "/usr/bin/codesign"
KEYCHAIN_NAME = "developer-id.keychain-db"
PARTITION_LIST = "apple-tool:,apple:,codesign:"


def certificate_password() -> str:
    if CERTIFICATE_PASSWORD_VARIABLE not in os.environ:
        raise ShipFailure(
            f"set {CERTIFICATE_PASSWORD_VARIABLE}: it opens the Developer ID certificate in {CERTIFICATE_VARIABLE}. "
            "`monkeys run <tool>` supplies them from the vault"
        )
    return os.environ[CERTIFICATE_PASSWORD_VARIABLE]


def user_search_list(scratch: Path) -> list[str]:
    listed = run([SECURITY, "list-keychains", "-d", "user"], scratch)
    return [line.strip().strip('"') for line in listed.splitlines() if line.strip()]


def set_user_search_list(keychains: list[str], scratch: Path) -> None:
    run([SECURITY, "list-keychains", "-d", "user", "-s", *keychains], scratch)


def import_certificate(keychain: Path, scratch: Path) -> None:
    password = certificate_password()
    with file_from_vault(CERTIFICATE_VARIABLE, ".p12") as certificate:
        run([SECURITY, "import", str(certificate), "-k", str(keychain), "-f", "pkcs12", "-T", CODESIGN, "-P", password], scratch)


def prepare_keychain(keychain: Path, keychain_password: str, scratch: Path) -> None:
    run([SECURITY, "set-keychain-settings", str(keychain)], scratch)
    run([SECURITY, "unlock-keychain", "-p", keychain_password, str(keychain)], scratch)
    import_certificate(keychain, scratch)
    run([SECURITY, "set-key-partition-list", "-S", PARTITION_LIST, "-s", "-k", keychain_password, str(keychain)], scratch)


@contextlib.contextmanager
def developer_id_keychain(scratch: Path) -> Iterator[Path]:
    certificate_password()
    keychain = scratch.resolve() / KEYCHAIN_NAME
    keychain_password = secrets.token_hex(32)
    search_list = user_search_list(scratch)
    run([SECURITY, "create-keychain", "-p", keychain_password, str(keychain)], scratch)
    try:
        prepare_keychain(keychain, keychain_password, scratch)
        set_user_search_list([*search_list, str(keychain)], scratch)
        yield keychain
    finally:
        try:
            set_user_search_list(search_list, scratch)
        finally:
            run([SECURITY, "delete-keychain", str(keychain)], scratch)
