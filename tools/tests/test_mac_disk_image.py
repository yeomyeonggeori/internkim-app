import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import mac_disk_image
from tauri_shipping import ShipFailure

VOLUME = Path("/Volumes/Sample")


class WaitForFinderTests(unittest.TestCase):
    def test_asks_again_until_finder_notices_the_volume(self) -> None:
        with mock.patch.object(mac_disk_image, "run", side_effect=["false\n", "false\n", "true\n"]) as asked, mock.patch.object(mac_disk_image.time, "sleep"):
            mac_disk_image.wait_for_finder(VOLUME, Path("/tmp"))

        self.assertEqual(asked.call_count, 3)

    def test_names_the_volume_finder_never_noticed(self) -> None:
        with mock.patch.object(mac_disk_image, "run", return_value="false\n"), mock.patch.object(mac_disk_image, "FINDER_WAIT_SECONDS", -1), self.assertRaises(ShipFailure) as raised:
            mac_disk_image.wait_for_finder(VOLUME, Path("/tmp"))

        self.assertIn(str(VOLUME), str(raised.exception))


if __name__ == "__main__":
    unittest.main()
