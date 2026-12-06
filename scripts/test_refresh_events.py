import csv
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock
from datetime import date
from refresh_events import calendar, filings, headlines, refresh


class EventsTests(unittest.TestCase):
    def test_calendar_distinguishes_civil_and_observed_dates(self):
        events = {(str(d), s, title) for y in (2021, 2022, 2023, 2024, 2025)
                  for d, title, s, _, _ in calendar(y)}
        self.assertIn(("2021-12-24", "NYSE", "Christmas Day"), events)
        self.assertIn(("2021-12-25", "Civil calendar", "Christmas Day"), events)
        self.assertNotIn(("2021-12-31", "NYSE", "New Year’s Day"), events)
        self.assertIn(("2025-01-09", "NYSE", "National Day of Mourning"), events)
        self.assertIn(("2024-06-07", "Perú", "Batalla de Arica y Día de la Bandera"), events)
        self.assertNotIn(("2023-06-07", "Perú", "Batalla de Arica y Día de la Bandera"), events)

    def test_sec_history_and_local_acceptance_date(self):
        historical = {"form": ["8-K"], "accessionNumber": ["0000000001-24-000001"],
                      "filingDate": ["2024-01-04"], "acceptanceDateTime": ["2024-01-04T01:00:00Z"],
                      "items": ["2.02,9.01"], "primaryDocDescription": ["8-K"]}
        get = Mock(side_effect=[{"filings": {"recent": {"form": []}, "files": [
            {"filingFrom": "2024-01-04", "filingTo": "2024-01-04", "name": "archive.json"}]}}, historical])
        start = end = date(2024, 1, 3)
        row, = filings(1, start, end, get)
        self.assertEqual(row[0], start)
        self.assertIn("Earnings", row[2])
        self.assertIn("2024-01-04T01:00:00Z", row[3])
        self.assertTrue(get.call_args.args[0].endswith("/archive.json"))

    def test_news_pagination_symbol_and_publication_date(self):
        page = {"published": "2024-02-05T02:00:00Z", "tickers": ["NVDA"],
                "benzinga_id": 123, "title": "Test news", "url": "https://example.org/item"}
        get = Mock(side_effect=[{"status": "OK", "results": [dict(page,tickers=["AMD"])],
                                 "next_url": "https://api.massive.com/benzinga/v2/news?cursor=2"},
                                {"status": "OK", "results": [page]}])
        day = date(2024, 2, 4)
        row, = headlines("NVDA", day, day, get)
        self.assertEqual(row[0], day)
        self.assertEqual(row[-1], "benzinga/123")
        self.assertEqual(get.call_count, 2)

    def test_publication_is_repeatable_and_a_failed_refresh_keeps_index(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/"prices").mkdir()
            (root/"portfolio.csv").write_text("symbol,category\nNVDA,Stock\n")
            (root/"prices"/"NVDA.csv").write_text("date,close\n2023-05-01,1\n2023-05-30,2\n")
            refresh(root)
            index = root/"events"/"index.csv"
            previous = index.read_bytes()
            refresh(root)
            self.assertEqual(previous,index.read_bytes())
            with self.assertRaises(OSError):
                refresh(root,Mock(side_effect=OSError("offline")))
            self.assertEqual(previous,index.read_bytes())
            # A successful but empty provider query is a different coverage state.
            refresh(root,lambda _: {"filings":{"recent":{"form":[]},"files":[]}})
            with index.open() as f:
                entry = next(r for r in csv.DictReader(f) if r["kind"] == "Filing")
            self.assertEqual((entry["count"],entry["status"]), ("0","covered"))
            latest = index.read_bytes()
            refresh(root)
            self.assertEqual(latest,index.read_bytes())
