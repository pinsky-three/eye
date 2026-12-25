"""Smoke-test a running Eye deployment using Python's standard library."""

import argparse
import csv
import gzip
import hashlib
import re
import io
from urllib.error import HTTPError
from urllib.parse import quote
from urllib.request import Request, urlopen


def check_events(get, required):
    try:
        response = get("/data/events/index.csv")
    except HTTPError as error:
        if error.code == 404 and not required:
            print("Price-only snapshot (no event index)")
            return
        raise
    with response:
        manifest = csv.DictReader(io.TextIOWrapper(response, encoding="utf-8"))
        if manifest.fieldnames != ["scope", "kind", "start", "end", "status", "count", "file"]:
            raise ValueError("Invalid event index columns")
        entries = list(manifest)
    if not entries:
        raise ValueError("Empty event index")
    # Bound the download even for a licensed ten-year news archive.
    checked = set()
    for e in sorted(entries, key=lambda e: int(e["count"])):
        if not int(e["count"]) or e["kind"] in checked:
            continue
        name = e["file"]
        if not re.fullmatch(r"[a-f0-9]{64}\.csv", name):
            raise ValueError("Invalid file name in event index")
        with get("/data/events/" + name) as shard:
            content = shard.read()
        if hashlib.sha256(content).hexdigest() != name[:-4]:
            raise ValueError(f"Invalid event archive digest for {name}")
        events = list(csv.DictReader(io.StringIO(content.decode("utf-8"))))
        if len(events) != int(e["count"]) or any(
                r["kind"] != e["kind"] or not e["start"] <= r["date"] <= e["end"] for r in events):
            raise ValueError(f"Event archive disagrees with index for {name}")
        checked.add(e["kind"])
    print(f"Event index and {len(checked)} available source types passed")


def check_deployment(base_url, require_events=False):
    def get(path, headers=None):
        request = Request(base_url.rstrip("/") + path, headers=headers or {})
        return urlopen(request, timeout=30)

    with get("/healthz") as response:
        if response.read().strip() != b"ok":
            raise ValueError("Unexpected response from /healthz")
    with get("/") as response:
        if b"/viewer.js" not in response.read():
            raise ValueError("Viewer bootstrap missing from index page")
    with get("/viewer.js") as response:
        if not response.read(1):
            raise ValueError("Empty viewer bootstrap")

    for name, mime in [("dashboard.js", "javascript"), ("model.js", "javascript"),
                       ("event-list.js", "javascript"), ("timeline.js", "javascript"), ("dashboard.css", "text/css"),
                       ("inter.ttf", "font")]:
        with get("/ui/" + name) as response:
            if mime not in response.headers.get_content_type() or not response.read(1):
                raise ValueError(f"Missing or invalid browser control asset: {name}")

    with get("/data/portfolio.csv") as response:
        rows = csv.DictReader(io.TextIOWrapper(response, encoding="utf-8"))
        symbols = [row["symbol"] for row in rows]
    if not symbols:
        raise ValueError("Portfolio contains no symbols")
    for symbol in symbols:
        with get("/data/prices/" + quote(symbol, safe="") + ".csv") as response:
            prices = csv.DictReader(io.TextIOWrapper(response, encoding="utf-8"))
            if prices.fieldnames != ["date", "close"] or next(prices, None) is None:
                raise ValueError(f"Missing prices for {symbol}")
    print(f"Health check, viewer page and {len(symbols)} price histories passed")

    check_events(get, require_events)
    for backend in ("webgpu", "webgl2"):
        for filename in ("eye.js", "eye_bg.wasm"):
            path = f"/wasm/{backend}/{filename}"
            with get(path, {"Accept-Encoding": "gzip"}) as response:
                if response.headers.get("Content-Encoding") != "gzip":
                    raise ValueError(f"Expected gzip encoding for {path}")
                with gzip.GzipFile(fileobj=response) as content:
                    body = content.read()
                if filename.endswith(".wasm"):
                    if response.headers.get_content_type() != "application/wasm":
                        raise ValueError(f"Wrong WebAssembly MIME type at {path}")
                    if not body.startswith(b"\0asm"):
                        raise ValueError(f"Invalid WebAssembly response at {path}")
                elif not body.strip():
                    raise ValueError(f"Empty JavaScript module at {path}")
        print(f"{backend} compressed JavaScript and WebAssembly passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base_url", help="Viewer origin, e.g. http://127.0.0.1:8080")
    parser.add_argument("--require-events", action="store_true", help="require a published event index")
    args = parser.parse_args()
    check_deployment(args.base_url, args.require_events)
