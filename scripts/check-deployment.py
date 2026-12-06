"""Smoke-test a running Eye deployment using Python's standard library."""

import argparse
import csv
import gzip
import io
from urllib.parse import quote
from urllib.request import Request, urlopen


def check_deployment(base_url):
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
    check_deployment(parser.parse_args().base_url)
