"""Build an immutable, same-origin event archive for Eye. See docs/events.md."""
import argparse
from contextlib import nullcontext
import zipfile
import csv
import hashlib
import io
import json
import os
import re
import tempfile
import time
from datetime import date, datetime, timedelta, timezone
from pathlib import Path
from urllib.error import HTTPError
from urllib.parse import quote, urlencode, urlsplit
from urllib.request import Request, urlopen
from zoneinfo import ZoneInfo

from event_calendar import calendar, DAY

NY = ZoneInfo("America/New_York")
COLUMNS = ("date", "kind", "title", "detail", "source", "url", "id")
INDEX = ("scope", "kind", "start", "end", "status", "count", "file")
CIKS = {"NVDA": [1045810], "AMD": [2488], "GOOGL": [1652044], "AMZN": [1018724],
        "TSM": [1046179], "AVGO": [1649338, 1730168], "CBRS": [2021728], "ANT": [2130357]}
SEC = "https://data.sec.gov/submissions/"
NEWS = "https://api.massive.com/benzinga/v2/news"


def fetch_json(url, headers):
    request = Request(url)
    for name, value in headers.items():
        request.add_unredirected_header(name, value)
    for attempt in range(4):
        time.sleep(0.22)
        try:
            with urlopen(request, timeout=60) as response:
                return json.load(response)
        except HTTPError as err:
            if err.code not in (429, 500, 502, 503, 504) or attempt == 3:
                raise
            time.sleep(max(2 ** attempt, int(err.headers.get("Retry-After", "0") or 0)))


def stamp(text):
    dt = datetime.fromisoformat(text.replace("Z", "+00:00"))
    if dt.tzinfo is None:
        raise ValueError(f"Timestamp without a timezone: {text}")
    return dt.astimezone(NY).date(), dt.astimezone(timezone.utc).isoformat().replace("+00:00", "Z")


def filings(cik, start, end, get):
    submission = get(f"{SEC}CIK{cik:010}.json")
    files = submission["filings"]
    blocks = [files["recent"]]
    # Filing date and acceptance date can differ around the edges of the archive.
    for ref in files["files"]:
        if ref["filingTo"] >= (start - 7 * DAY).isoformat() and ref["filingFrom"] <= (end + 7 * DAY).isoformat():
            blocks.append(get(SEC + quote(ref["name"], safe="")))
    for block in blocks:
        for i, form in enumerate(block["form"]):
            if form not in ("8-K", "6-K", "8-K/A", "6-K/A"):
                continue
            accession = block["accessionNumber"][i]
            filed = block["filingDate"][i]
            accepted = block["acceptanceDateTime"][i] if "acceptanceDateTime" in block else None
            day, when = stamp(accepted) if accepted else (date.fromisoformat(filed), "time unavailable")
            if not start <= day <= end:
                continue
            items = block["items"][i]
            title = block["primaryDocDescription"][i] or "Current report"
            if "2.02" in {v.strip() for v in items.split(",")}:
                title = "Earnings results"
            url = f"https://www.sec.gov/Archives/edgar/data/{cik}/{accession.replace('-', '')}/{accession}-index.htm"
            yield (day, "Filing", f"{title} ({form})", f"Accepted {when} · filed {filed} · {accession}" +
                   (f" · items {items}" if items else ""), "SEC EDGAR", url, f"sec/{accession}")


def headlines(symbol, start, end, get):
    def boundary(day):
        return datetime.combine(day, datetime.min.time(), NY).astimezone(timezone.utc)
    query = {"tickers": symbol, "published.gte": boundary(start).isoformat(),
             "published.lte": (boundary(end + DAY) - timedelta(microseconds=1)).isoformat(),
             "sort": "published.asc", "limit": 1000}
    url = NEWS + "?" + urlencode(query)
    seen = set()
    while url:
        location = urlsplit(url)
        if (location.scheme, location.netloc, location.path) != ("https", "api.massive.com", "/benzinga/v2/news") or url in seen:
            raise ValueError("Unexpected Benzinga pagination link")
        seen.add(url)
        page = get(url)
        if page.get("status") != "OK":
            raise ValueError("Benzinga returned incomplete coverage")
        for record in page["results"]:
            day, when = stamp(record["published"])
            if start <= day <= end and symbol in record["tickers"]:
                detail = f"Published {when} · America/New_York date"
                if record.get("last_updated"):
                    _, updated = stamp(record["last_updated"])
                    detail += f" · updated {updated}"
                yield (day, "Headline", record["title"], detail, "Benzinga via Massive",
                       record["url"], f"benzinga/{record['benzinga_id']}")
        url = page.get("next_url")


def encoded(columns, rows):
    output = io.StringIO(newline="")
    writer = csv.writer(output, lineterminator="\n")
    writer.writerow(columns)
    writer.writerows(rows)
    return output.getvalue().encode()


def publish(path, content):
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        tmp.write(content)
        os.chmod(tmp.name, 0o644)
        tmp.flush()
        os.fsync(tmp.fileno())
    try:
        os.replace(tmp.name, path)
    finally:
        Path(tmp.name).unlink(missing_ok=True)


def bounds(data, assets):
    dates = []
    for asset in assets:
        with (data / "prices" / (asset["symbol"] + ".csv")).open() as stream:
            dates.extend(date.fromisoformat(row["date"]) for row in csv.DictReader(stream))
    end = max(dates)
    try:
        start = end.replace(year=end.year - 10)
    except ValueError:
        start = end.replace(year=end.year - 10, day=28)
    return min(d for d in dates if d > start), end


def examples(symbol):
    with Path(__file__).with_name("filing_examples.csv").open() as stream:
        for r in csv.DictReader(stream):
            if symbol == r["symbol"]:
                day, utc = stamp(datetime.fromisoformat(r["accepted_et"]).replace(tzinfo=NY).isoformat())
                yield (day, "Filing", r["title"], f"Accepted {utc} · {r['accession']}", "SEC EDGAR",
                       r["url"], f"sec/{r['accession']}")


def refresh(data, sec_get=None, news_key=None):
    with (data / "portfolio.csv").open() as stream:
        assets = list(csv.DictReader(stream))
    symbols = [a["symbol"] for a in assets]
    if any(not re.fullmatch(r"[a-zA-Z0-9_.=^-]+", s) for s in symbols) or len(set(symbols)) != len(symbols):
        raise ValueError("Invalid or duplicate symbol in portfolio.csv")
    start, end = bounds(data, assets)
    root = data / "events"
    root.mkdir(exist_ok=True)
    index = root / "index.csv"
    old = {}
    if index.exists():
        with index.open() as stream:
            old = {(r["scope"], r["kind"], r["start"], r["end"]): list(r.values()) for r in csv.DictReader(stream)}
    rows = []

    def store(scope, kind, records, missing):
        unique = {r[-1]: r for r in records}
        for year in range(start.year, end.year + 1):
            lo, hi = max(start, date(year, 1, 1)), min(end, date(year, 12, 31))
            key = (scope, kind, str(lo), str(hi))
            part = sorted(r for r in unique.values() if lo <= r[0] <= hi)
            if missing and key in old and old[key][4] == "covered":
                rows.append(old[key])
                continue
            if missing and not part:
                rows.append(old.get(key, [*key, missing, 0, ""]))
                continue
            name = ""
            if part:
                content = encoded(COLUMNS, part)
                name = hashlib.sha256(content).hexdigest() + ".csv"
                if not (root / name).exists():
                    publish(root / name, content)
            rows.append([*key, "selected examples only" if missing else "covered", len(part), name])

    records = []
    for year in range(start.year, end.year + 1):
        for day, title, source, detail, url in calendar(year):
            records.append((day, "Calendar", title, detail, source, url, f"calendar/{source}/{day}/{title}"))
    store("*", "Calendar", records, None)
    for asset in assets:
        symbol = asset["symbol"]
        ciks = CIKS.get(symbol, []) if asset["category"] == "Stock" else []
        # A provider that was not requested preserves matching coverage from the last refresh.
        filings_missing = "no issuer mapping" if not ciks else "not imported" if not sec_get else None
        sec_rows = examples(symbol) if ciks and filings_missing else (
            r for cik in ciks for r in filings(cik, start, end, sec_get))
        store(symbol, "Filing", sec_rows, filings_missing)
        eligible = asset["category"] in ("Stock", "ETF")
        missing = "outside ticker feed" if not eligible else "not imported" if not news_key else None
        news_rows = [] if missing else headlines(symbol, start, end,
                    lambda url: fetch_json(url, {"Authorization": f"Bearer {news_key}"}))
        store(symbol, "Headline", news_rows, missing)
    publish(index, encoded(INDEX, rows))
    print(f"Published {start} through {end}: " + ", ".join(
        f"{kind} {sum(int(r[5]) for r in rows if r[1] == kind)}" for kind in ("Calendar", "Filing", "Headline")))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--data", type=Path, default=Path("data"))
    group = cli.add_mutually_exclusive_group()
    group.add_argument("--sec-zip", type=Path, help="read the official EDGAR submissions.zip offline")
    group.add_argument("--sec", action="store_true", help="refresh SEC submissions using SEC_USER_AGENT")
    cli.add_argument("--licensed-news", action="store_true", help="publish licensed Benzinga metadata using MASSIVE_API_KEY")
    args = cli.parse_args()
    agent = os.getenv("SEC_USER_AGENT") if args.sec else None
    key = os.getenv("MASSIVE_API_KEY") if args.licensed_news else None
    if args.sec and not agent:
        cli.error("--sec requires SEC_USER_AGENT with operator contact information")
    if args.licensed_news and not key:
        cli.error("--licensed-news requires MASSIVE_API_KEY and redistribution rights")
    with zipfile.ZipFile(args.sec_zip) if args.sec_zip else nullcontext() as archive:
        get = None
        if archive is not None:
            def get(url):
                with archive.open(url.removeprefix(SEC)) as f:
                    return json.load(f)
        elif agent:
            def get(url):
                return fetch_json(url, {"User-Agent": agent})
        refresh(args.data, get, key)
