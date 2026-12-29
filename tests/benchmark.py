"""Chromium cold/warm navigation, first editor and event-to-paint samples."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import gzip
import json
from pathlib import Path
import statistics
import sys
from threading import Thread
import time
from playwright.sync_api import sync_playwright


class Quiet(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def serve(root):
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Quiet, directory=root))
    Thread(target=server.serve_forever, daemon=True).start()
    return "http://127.0.0.1:" + str(server.server_port)


def measure(page, action):
    start = time.perf_counter_ns()
    action()
    page.evaluate("()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r(0))))")
    return round((time.perf_counter_ns() - start) / 1e6, 1)


def benchmark(root, legacy):
    url = serve(root)
    files = [p for p in root.rglob("*") if p.is_file()]
    result = {"gzip": sum(len(gzip.compress(f.read_bytes(), mtime=0)) for f in files),
              "bytes": sum(f.stat().st_size for f in files)}
    with sync_playwright() as pw:
        browser = pw.chromium.launch()
        result["browser"] = browser.version
        for run in range(5):
            page = browser.new_page(viewport={"width": 1366, "height": 768}, locale="zh-CN")
            def load():
                page.goto(url)
                page.locator('[aria-label="正文 Markdown"]' if legacy else '[data-ready="true"]').first.wait_for()
            for key in ["cold", "warm"]:
                result.setdefault(key, []).append(measure(page, load))
            if run < 4:
                page.close()
        if not legacy:
            result["new"] = measure(page, lambda: (page.get_by_test_id("new").click(),
                page.locator('[aria-label="正文 Markdown"]').first.wait_for()))
        body = page.locator('[aria-label="正文 Markdown"]').first
        session = page.context.new_cdp_session(page)
        def heap():
            session.send("HeapProfiler.collectGarbage")
            return session.send("Runtime.getHeapUsage")["usedSize"]
        for key, size in [("short", 100), ("long", 100000)]:
            body.fill("文" * size)
            body.press("End")
            result[key] = [measure(page, lambda: page.keyboard.type("x")) for _ in range(12)]
        result["heap"] = [heap()]
        for _ in range(6):
            for _ in range(50):
                page.keyboard.type("a")
            page.wait_for_timeout(9500)
            result["heap"].append(heap())
        browser.close()
    return result


if __name__ == "__main__":
    data = benchmark(Path(sys.argv[1]), sys.argv[2] == "old")
    Path(sys.argv[3]).write_text(json.dumps(data, indent=2), encoding="utf8")
    print({k: statistics.median(v) if isinstance(v, list) else v for k, v in data.items()})
