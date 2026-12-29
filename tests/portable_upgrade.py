"""Exercise a stopped-profile backup, upgrade and restore using two Windows portable builds."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import sys
import tempfile
import time
from urllib.request import urlopen

from playwright.sync_api import sync_playwright


def hashes(root):
    return {p.relative_to(root): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in root.rglob("*") if p.is_file()}


def desktop(folder, profile, title=None):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env = dict(os.environ, WORKBENCH_DATA_DIR=str(profile),
               WEBVIEW2_USER_DATA_FOLDER=str(profile.parent / "webview"),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1")
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = 0
    process = subprocess.Popen([folder / ("suseng.exe" if (folder/"suseng.exe").exists() else "publishing-workbench.exe")], cwd=profile, env=env, startupinfo=startup)
    try:
        for _ in range(150):
            assert process.poll() is None
            try:
                with urlopen(f"http://127.0.0.1:{port}/json/version", timeout=1):
                    break
            except OSError:
                time.sleep(.2)
        with sync_playwright() as pw:
            browser = pw.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
            page = browser.contexts[0].pages[0]
            page.wait_for_load_state("networkidle")
            if (folder/"suseng.exe").exists():
                page.wait_for_selector('[data-ready=true]')
                page.get_by_role("button", name="作品", exact=True).click()
                page.locator(".entry").first.wait_for()
                if title:
                    page.get_by_label("菜单").click()
                    page.get_by_text("Editor · 高级编辑与导入").click()
            if title:
                page.get_by_label("文章标题").fill(title)
                page.get_by_role("button", name="保存本地", exact=True).click()
                page.get_by_text("已保存到本机").wait_for()
            data = page.evaluate("() => window.__TAURI_INTERNALS__.invoke('load_workspace')")
            browser.close()
            return data["content"]
    finally:
        process.terminate()
        process.wait(timeout=20)


def run(old, new, base):
    profile = base / "profile"
    root = profile / "content"
    (root / "drafts/posts").mkdir(parents=True)
    config = profile / "config.json"
    config.write_text(json.dumps({"sources": {"sample": str(root)}}), encoding="utf8")
    path = "drafts/posts/migration.md"
    draft = "---\ntitle: Migration\nslug: migration\ndate: 2026-12-17\nstatus: draft\ndescription: Backup\ntags: []\n---\nOld"
    (root / path).write_bytes(draft.encode())

    def agent(folder, tool, **args):
        return json.loads(subprocess.check_output([folder / "workbench-agent.exe", tool, json.dumps(args)],
                          env=dict(os.environ, WORKBENCH_AGENT=str(config))))

    before = desktop(old, profile, "Confluence recovery sample")
    asset = agent(old, "list_assets")[0]
    plan = agent(old, "propose_changes", source_id="sample", path=path, version=asset["version"], body=draft+" edit")
    backup = base / "backup"
    shutil.copytree(profile, backup)
    assert hashes(profile) == hashes(backup)
    assert desktop(new, profile) == before
    context = agent(new, "article_context", asset_id=asset["asset_id"])
    assert context["asset"] == asset and context["untrusted_content"] == draft
    assert context["checkpoints"][0]["plan_id"] == plan["plan_id"]
    assert agent(new, "inspect_plan", plan_id=plan["plan_id"])["state"] == "pending"
    with sqlite3.connect(profile / "workbench.sqlite3") as db:
        assert db.execute("PRAGMA user_version").fetchone()[0] == 1
        assert db.execute("PRAGMA integrity_check").fetchone()[0] == "ok"
    db.close()
    after = desktop(new, profile, "Atelier edited sample")
    assert after["article_id"] == before["article_id"] and after["title"] != before["title"]
    profile.rename(base / "upgraded")
    shutil.copytree(backup, profile)
    assert hashes(profile) == hashes(backup)
    assert desktop(old, profile) == before
    assert agent(old, "list_assets")[0] == asset
    assert agent(old, "inspect_plan", plan_id=plan["plan_id"])["state"] == "pending"
    print("Portable backup, upgrade, immutable proposal, article identity and old-version restore passed")


if __name__ == "__main__":
    # Preserve both sets for inspection. WebView2 may still hold its own cache after exit.
    tmp = Path(tempfile.mkdtemp(prefix="atelier-upgrade-"))
    print("Isolated upgrade evidence", tmp)
    run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), tmp)
