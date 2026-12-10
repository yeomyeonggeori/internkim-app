"""A file whose bytes arrive base64 in an environment variable that `monkeys run` fills from the vault.

The tools that need such a file write it to a private temporary file for as long
as they use it and remove it afterwards, so the file never lives in the tree or
at a path on one person's machine.
"""

import base64
import binascii
import contextlib
import os
import tempfile
from collections.abc import Iterator
from pathlib import Path

from tauri_shipping import ShipFailure

TEMPORARY_FILE_PREFIX = "internkim-vault-"


def bytes_from_vault(variable: str) -> bytes:
    encoded = "".join(os.environ.get(variable, "").split())
    if not encoded:
        raise ShipFailure(
            f"set {variable}: run `base64 -i <file> | monkeys remember {variable}` once, "
            "then run the tool through `monkeys run`"
        )
    try:
        return base64.b64decode(encoded, validate=True)
    except binascii.Error as undecodable:
        raise ShipFailure(f"{variable} is not base64: store the file again with `base64 -i <file> | monkeys remember {variable}`") from undecodable


@contextlib.contextmanager
def file_from_vault(variable: str, suffix: str) -> Iterator[Path]:
    contents = bytes_from_vault(variable)
    descriptor, name = tempfile.mkstemp(prefix=TEMPORARY_FILE_PREFIX, suffix=suffix)
    path = Path(name)
    try:
        with os.fdopen(descriptor, "wb") as file:
            file.write(contents)
        yield path
    finally:
        path.unlink(missing_ok=True)
