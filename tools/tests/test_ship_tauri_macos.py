import importlib.machinery
import importlib.util
import plistlib
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
loader = importlib.machinery.SourceFileLoader("ship_tauri_macos", str(TOOLS / "ship-tauri-macos"))
ship_tauri_macos = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
loader.exec_module(ship_tauri_macos)

PROGRAM_ENTITLEMENTS = TOOLS.parent / ship_tauri_macos.PROGRAM_ENTITLEMENTS
JIT = "com.apple.security.cs.allow-jit"


def bundled(name: str) -> Path:
    return Path("internkim.app/Contents/MacOS") / name


class SigningTheBundledPrograms(unittest.TestCase):
    def test_moli_is_signed_with_entitlements_that_let_v8_compile_under_the_hardened_runtime(self) -> None:
        arguments = ship_tauri_macos.program_signing_arguments(bundled("moli"), PROGRAM_ENTITLEMENTS)
        self.assertEqual(arguments[0], "--entitlements")
        self.assertEqual(plistlib.loads(Path(arguments[1]).read_bytes()), {JIT: True})

    def test_a_program_with_no_entitlements_of_its_own_is_signed_with_none(self) -> None:
        for name in ("agent-desktop", "agent-browser", "internkim-browser-station"):
            self.assertEqual(ship_tauri_macos.program_signing_arguments(bundled(name), PROGRAM_ENTITLEMENTS), [str(bundled(name))])

    def test_entitlements_are_found_by_the_program_name_alone(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            entitlements = Path(directory) / "moli.entitlements"
            entitlements.write_bytes(plistlib.dumps({JIT: True}))
            self.assertEqual(
                ship_tauri_macos.program_signing_arguments(bundled("moli"), Path(directory)),
                ["--entitlements", str(entitlements), str(bundled("moli"))],
            )


class WhatTheProvisioningProfileMustGrant(unittest.TestCase):
    PUSH = "com.apple.developer.aps-environment"
    MICROPHONE = "com.apple.security.device.audio-input"

    def test_an_entitlement_the_profile_lacks_is_a_gap(self) -> None:
        self.assertEqual(ship_tauri_macos.profile_gaps({}, {self.PUSH: "production"}), [self.PUSH])

    def test_an_entitlement_the_profile_grants_another_value_for_is_a_gap(self) -> None:
        self.assertEqual(ship_tauri_macos.profile_gaps({self.PUSH: "development"}, {self.PUSH: "production"}), [self.PUSH])

    def test_an_entitlement_the_profile_grants_is_no_gap(self) -> None:
        self.assertEqual(ship_tauri_macos.profile_gaps({self.PUSH: "production"}, {self.PUSH: "production"}), [])

    def test_a_hardened_runtime_entitlement_needs_no_profile(self) -> None:
        self.assertEqual(ship_tauri_macos.profile_gaps({}, {self.MICROPHONE: True, JIT: True}), [])


if __name__ == "__main__":
    unittest.main()
