from pathlib import Path
import tempfile
import unittest

from native_startup import native_startup


class StartupTimeline(unittest.TestCase):
    def read(self, *records, partial=False):
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / "app.log"
            log.write_text("Unrelated GTK output\n" + "".join(
                f"studio-startup {record}\n" for record in records
            ))
            return native_startup(log, partial=partial)

    def test_offline_report_can_stop_without_catalog_or_session(self):
        milestones = ("Start 0us", "Activate 17us", "Painted 156000us")
        self.assertEqual(
            self.read(*milestones, partial=True),
            {"Start": 0.0, "Activate": 0.017, "Painted": 156.0},
        )
        with self.assertRaises(AssertionError):
            self.read(*milestones)
        self.assertEqual(self.read(partial=True), {})

    def test_partial_report_still_checks_names_order_and_uniqueness(self):
        for rows in (
            ("Start 0us", "Start 1us"),
            ("Start 100us", "Painted 1us"),
            ("Unexpected 0us",),
            ("Start 4ms",),
        ):
            with self.subTest(rows=rows), self.assertRaises(AssertionError):
                self.read(*rows, partial=True)

    def test_foreground_and_gateway_can_overlap(self):
        # Worker output can race the UI thread. Only order within each
        # dependent sequence matters.
        rows = (
            "Start 0us", "Activate 500us", "Widgets 900us", "GatewaySpawn 800us",
            "Present 950us", "Realized 1020us", "Mapped 1050us", "PresentReturned 1100us",
            "Painted 1400us", "GatewayReady 1200us", "Preferences 1300us",
            "ApplyPreferences 1450us", "Registry 1500us", "ApplyRegistry 1510us",
            "Catalog 2000us", "History 3100us",
        )
        self.assertEqual(self.read(*rows)["History"], 3.1)


if __name__ == "__main__":
    unittest.main()
