"""The App Store Connect API key, which `monkeys run` supplies from the vault.

`.monkeys` names the three variables: the key id, the issuer id, and the `.p8`
file itself, base64. Tools that hand the key to Apple's command line programs
get an environment whose `APPLE_API_KEY_PATH` points at a private copy of the
file that lasts as long as they need it; tools that sign a request token
themselves read the identity and the key text.
"""

import contextlib
import os
from collections.abc import Iterator

from tauri_shipping import ShipFailure
from vault_files import bytes_from_vault, file_from_vault

KEY_IDENTIFIER_VARIABLE = "APPLE_API_KEY"
ISSUER_VARIABLE = "APPLE_API_ISSUER"
PRIVATE_KEY_VARIABLE = "APPLE_API_KEY_P8_BASE64"
PRIVATE_KEY_PATH_VARIABLE = "APPLE_API_KEY_PATH"
API_KEY_VARIABLES = (KEY_IDENTIFIER_VARIABLE, ISSUER_VARIABLE, PRIVATE_KEY_VARIABLE)


def refuse_a_missing_key(purpose: str) -> None:
    missing = [name for name in API_KEY_VARIABLES if not os.environ.get(name, "").strip()]
    if missing:
        raise ShipFailure(
            f"set {', '.join(missing)}: the App Store Connect API key {purpose}. "
            "`monkeys run <tool>` supplies them from the vault"
        )


@contextlib.contextmanager
def api_key_environment(purpose: str) -> Iterator[dict[str, str]]:
    refuse_a_missing_key(purpose)
    with file_from_vault(PRIVATE_KEY_VARIABLE, ".p8") as private_key:
        environment = {name: value for name, value in os.environ.items() if name != PRIVATE_KEY_VARIABLE}
        environment[PRIVATE_KEY_PATH_VARIABLE] = str(private_key)
        yield environment


def api_key_identity() -> tuple[str, str]:
    refuse_a_missing_key("signs the request token")
    return os.environ[KEY_IDENTIFIER_VARIABLE], os.environ[ISSUER_VARIABLE]


def private_key_text() -> str:
    refuse_a_missing_key("signs the request token")
    return bytes_from_vault(PRIVATE_KEY_VARIABLE).decode()
