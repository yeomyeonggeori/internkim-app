"""Pack the signed Mac app into the archive an installed app updates itself from.

The updater takes a gzipped tar of the app and a signature over it, made with
the updater's own key: that signature, which the installed app checks against
the public key it was built with, is the only thing that lets a download
replace the app. Tauri would make both during the build, but this app is
built unsigned and signed afterwards, so the archive is packed here from the
signed app instead.

The app is copied out of the checkout before the checkout is removed, and it
is stapled before it is packed, so a Mac that is offline the first time the
updated app starts still finds its notarization ticket.

Released files are named by RELEASE_FILE_STEM, never by the app: GitHub
rewrites a space in an asset's name, and the address in `latest.json` would
then lead nowhere.
"""

import os
from pathlib import Path

from tauri_shipping import ShipFailure, run

UPDATER_KEY_VARIABLE = "TAURI_SIGNING_PRIVATE_KEY"
UPDATER_KEY_PASSWORD_VARIABLE = "TAURI_SIGNING_PRIVATE_KEY_PASSWORD"
RELEASE_FILE_STEM = "internkim"
ARCHIVE_SUFFIX = ".app.tar.gz"
SIGNATURE_SUFFIX = ".sig"


def missing_updater_key_variables() -> list[str]:
    missing = [] if os.environ.get(UPDATER_KEY_VARIABLE, "").strip() else [UPDATER_KEY_VARIABLE]
    if UPDATER_KEY_PASSWORD_VARIABLE not in os.environ:
        missing.append(UPDATER_KEY_PASSWORD_VARIABLE)
    return missing


def refuse_a_missing_updater_key() -> None:
    missing = missing_updater_key_variables()
    if missing:
        raise ShipFailure(
            f"set {', '.join(missing)}: the updater key signs the archive installed apps update from. "
            "`monkeys run <tool>` supplies them from the vault"
        )


def kept_application(application: Path, scratch: Path) -> Path:
    kept = scratch / "update" / application.name
    kept.parent.mkdir(parents=True, exist_ok=True)
    run(["ditto", str(application), str(kept)], scratch)
    return kept


def archive_name(version: str, architecture: str) -> str:
    return f"{RELEASE_FILE_STEM}_{version}_{architecture}{ARCHIVE_SUFFIX}"


def signed_update_archive(application: Path, version: str, architecture: str, scratch: Path, environment: dict[str, str]) -> tuple[Path, Path]:
    run(["xcrun", "stapler", "staple", str(application)], scratch)
    archive = scratch / archive_name(version, architecture)
    run(["tar", "-czf", str(archive), "-C", str(application.parent), application.name], scratch, {**environment, "COPYFILE_DISABLE": "1"})
    run(["cargo", "tauri", "signer", "sign", str(archive)], scratch, environment)
    signature = archive.with_name(archive.name + SIGNATURE_SUFFIX)
    if not signature.is_file():
        raise ShipFailure(f"cargo tauri signer sign left no {signature.name} beside {archive.name}")
    return archive, signature
