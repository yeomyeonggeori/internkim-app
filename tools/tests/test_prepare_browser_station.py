import hashlib
import importlib.machinery
import importlib.util
import io
import json
import tarfile
import tempfile
import unittest
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
loader = importlib.machinery.SourceFileLoader("prepare_browser_station", str(TOOLS / "prepare-browser-station"))
prepare_browser_station = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
loader.exec_module(prepare_browser_station)

TAG = "v9.9.9"
TARGET = "aarch64-apple-darwin"
STATION = b"the station program"
MOLI = b"the moli program"
MOLI_PATH = "moli-v1.1.31-aarch64-apple-darwin/moli"


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def moli_archive(program: bytes) -> bytes:
    packed = io.BytesIO()
    with tarfile.open(fileobj=packed, mode="w:gz") as archive:
        member = tarfile.TarInfo(MOLI_PATH)
        member.size = len(program)
        archive.addfile(member, io.BytesIO(program))
    return packed.getvalue()


class PreparingTheBrowserStation(unittest.TestCase):
    def setUp(self) -> None:
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.scratch = Path(scratch.name)
        self.releases = self.scratch / "releases"
        self.binaries = self.scratch / "binaries"
        self.release = self.releases / TAG
        self.release.mkdir(parents=True)
        archive = moli_archive(MOLI)
        (self.scratch / "moli.tar.gz").write_bytes(archive)
        self.publish(STATION, digest(archive))

    def publish(self, station: bytes, moli_digest: str) -> None:
        manifest = {
            "darwin-arm64": {
                "program": "internkim-browser-station-darwin-arm64",
                "moli": {"version": "1.1.31", "url": (self.scratch / "moli.tar.gz").as_uri(), "sha256": moli_digest, "pathInsideArchive": MOLI_PATH},
            }
        }
        assets = {"internkim-browser-station-darwin-arm64": STATION, "internkim-browser-station.json": json.dumps(manifest).encode()}
        (self.release / "SHA256SUMS").write_text("".join(f"{digest(data)}  {name}\n" for name, data in assets.items()))
        assets["internkim-browser-station-darwin-arm64"] = station
        for name, data in assets.items():
            (self.release / name).write_bytes(data)

    def prepare(self, target: str = TARGET) -> str:
        return prepare_browser_station.prepare(target, TAG, self.releases.as_uri(), self.binaries)

    def placed(self) -> list[str]:
        return sorted(path.name for path in self.binaries.iterdir()) if self.binaries.exists() else []

    def test_places_the_station_and_its_moli_from_the_pinned_release_ready_to_run(self) -> None:
        self.prepare()
        station = self.binaries / f"internkim-browser-station-{TARGET}"
        moli = self.binaries / f"moli-{TARGET}"
        self.assertEqual((station.read_bytes(), moli.read_bytes()), (STATION, MOLI))
        self.assertTrue(station.stat().st_mode & 0o111 and moli.stat().st_mode & 0o111)

    def test_refuses_a_station_its_release_does_not_vouch_for(self) -> None:
        self.publish(b"another program", digest(moli_archive(MOLI)))
        with self.assertRaisesRegex(prepare_browser_station.PrepareFailure, "not the file its SHA256SUMS lists"):
            self.prepare()
        self.assertEqual(self.placed(), [])

    def test_refuses_a_moli_that_is_not_the_one_internkim_pins(self) -> None:
        self.publish(STATION, digest(b"another archive"))
        with self.assertRaisesRegex(prepare_browser_station.PrepareFailure, "is not the Moli 1.1.31 internkim pins"):
            self.prepare()
        self.assertEqual(self.placed(), [])

    def test_names_the_file_a_release_that_is_not_published_lacks(self) -> None:
        with self.assertRaisesRegex(prepare_browser_station.PrepareFailure, "v0.0.0/SHA256SUMS could not be fetched"):
            prepare_browser_station.prepare(TARGET, "v0.0.0", self.releases.as_uri(), self.binaries)
        self.assertEqual(self.placed(), [])

    def test_downloads_nothing_once_the_pinned_release_is_placed(self) -> None:
        self.prepare()
        (self.release / "SHA256SUMS").unlink()
        self.assertIn("already placed", self.prepare())

    def test_places_nothing_for_a_target_internkim_releases_no_station_for(self) -> None:
        self.assertIn("no browser station", self.prepare("x86_64-unknown-linux-gnu"))
        self.assertEqual(self.placed(), [])


if __name__ == "__main__":
    unittest.main()
