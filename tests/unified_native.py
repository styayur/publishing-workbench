"""Opt-in Windows acceptance against a trusted disposable Unified Site engine.

Run in a restricted scratch environment with no production credentials or remotes.
All destinations, WebView2 data and draft sources are created under TEMP.
Never print content, paths, receipts or rendered HTML.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import sqlite3
import subprocess
import tempfile
import time
from urllib.request import urlopen

from playwright.sync_api import expect, sync_playwright


def run():
    binaries = Path(os.environ["WORKBENCH_TEST_BIN"]).resolve()
    engine = Path(os.environ["WORKBENCH_UNIFIED_ENGINE"]).resolve()
    revision = os.environ["WORKBENCH_UNIFIED_REVISION"]
    initial_tasks = set(Path(tempfile.gettempdir()).glob("workbench-build-*"))
    initial_exports = set((engine/".build").glob("workbench-build-*"))
    work = Path(tempfile.mkdtemp(prefix="unified-"))
    env = {**os.environ, "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "NUL",
           "GIT_ALLOW_PROTOCOL": "file", "GIT_TERMINAL_PROMPT": "0",
           "WORKBENCH_DATA_DIR": str(work), "WEBVIEW2_USER_DATA_FOLDER": str(work/"webview")}

    def git(directory, *args):
        return subprocess.check_output(["git", "-c", "core.autocrlf=false",
            "-c", "user.name=Fixture", "-c", "user.email=test@example.invalid", *args],
            cwd=directory, env=env, stderr=subprocess.PIPE).strip()

    assert not git(engine, "remote")
    assert git(engine, "rev-parse", "HEAD").decode() == revision
    assert not git(engine, "status", "--porcelain")
    target = work/"destination"
    git(work, "clone", "--no-hardlinks", str(engine), str(target))
    git(target, "remote", "remove", "origin")
    assert not git(target, "remote")
    posts = target/"content/published/posts"
    published = posts/"atelier-proof.md"
    assert not published.exists()
    source = work/"workspace"
    (source/"drafts/posts").mkdir(parents=True)
    config = work/"agent.json"
    config.write_text(json.dumps({"sources": {"demo": str(source)}}), encoding="utf8")
    env["WORKBENCH_AGENT"] = str(config)

    def agent(tool, **args):
        return json.loads(subprocess.check_output([binaries/"workbench-agent.exe", tool,
            json.dumps(args)], env=env, cwd=work, stderr=subprocess.PIPE))

    path = "drafts/posts/atelier-proof.md"
    body = """---
title: Atelier proof
slug: atelier-proof
date: 2026-12-16
status: draft
description: Offline integration
tags: []
---
ATELIER_PROOF_ONE
"""
    plan = agent("propose_changes", source_id="demo", version="new", path=path, body=body)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    url = f"http://127.0.0.1:{port}"
    env["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS"] = (
        f"--remote-debugging-port={port} --remote-debugging-address=127.0.0.1")
    binary = work/"app/bin/windows/release/publishing-workbench.exe"
    binary.parent.mkdir(parents=True)
    shutil.copy2(binaries/binary.name, binary)
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = 0
    proc = subprocess.Popen([binary], env=env, cwd=work/"app", startupinfo=startup)
    try:
        for _ in range(120):
            assert proc.poll() is None
            try:
                with urlopen(url+"/json/version", timeout=1) as response:
                    if response.status == 200:
                        break
            except OSError:
                time.sleep(.25)
        else:
            raise RuntimeError("WebView2 timeout")
        with sync_playwright() as playwright:
            browser = playwright.chromium.connect_over_cdp(url)
            page = browser.contexts[0].pages[0]
            page.wait_for_load_state("networkidle")
            errors = []
            page.on("pageerror", lambda _: errors.append(True))

            def invoke(command, **kwargs):
                return page.evaluate("""([c,a])=>window.__TAURI_INTERNALS__.invoke(c,a)
                    .catch(e=>e.code)""", [command, kwargs])

            cfg = next(g["config"] for g in invoke("detect_gardens")
                       if Path(g["config"]["repository_path"]) == target)
            assert cfg["profile"] == "Unified Site"
            assert cfg["auto_push"] == cfg["auto_commit"] == "false"
            invoke("save_config", id="git-content", config=cfg, clearSecrets=[])
            page.get_by_role("button", name="Agent", exact=True).click()

            def approve(proposal):
                page.get_by_text("刷新任务与资产").click()
                page.get_by_text("pending · "+path).click()
                expect(page.locator("pre")).to_contain_text("ATELIER_PROOF")
                page.get_by_text("批准此草稿").click()
                expect(page.get_by_text("approved · "+path)).to_be_visible()
                assert agent("execute_plan", plan_id=proposal["plan_id"])["state"] == "completed"
                page.get_by_text("刷新任务与资产").click()
                page.get_by_text("completed · "+path).first.click()

            approve(plan)
            assert (source/path).is_file() and not published.exists()
            print("Discovery and separate desktop draft approval passed", flush=True)

            def gate(proposal, preview=None):
                preview = preview or {}
                return invoke("garden_publication", planId=proposal["plan_id"],
                              confirmation=preview.get("confirmation"), issued=preview.get("issued"))

            # Only the disposable checkout is changed. A broken internal link
            # must stop authorization before a publication job exists.
            essay = next(posts.glob("*.md"))
            clean = essay.read_bytes()
            essay.write_bytes(clean+b"\n\n[missing](/atelier-route-does-not-exist)\n")
            git(target, "commit", "-qam", "broken fixture")
            rejection = gate(plan)
            assert rejection == "garden_build" and not published.exists()
            with sqlite3.connect(work/"workbench.sqlite3") as db:
                assert not db.execute("SELECT count(*) FROM publish_jobs").fetchone()[0]
            essay.write_bytes(clean)
            git(target, "commit", "-qam", "restored fixture")
            preview = gate(plan)
            assert "ATELIER_PROOF_ONE" in preview["rendered"] and not published.exists()
            assert gate(plan, dict(preview, issued=preview["issued"]-301)) == "conflict"
            assert not published.exists()
            stale = target/"content/drafts/changed.txt"
            stale.write_text("changed")
            assert gate(plan, preview) == "git_dirty" and not published.exists()
            # An ignored file passes the clean-worktree check, but must still
            # invalidate the confirmation through the projection fingerprint.
            with (target/".git/info/exclude").open("a") as exclude:
                exclude.write("\n/content/drafts/changed.txt\n")
            assert gate(plan, preview) == "conflict" and not published.exists()
            stale.unlink()
            assert gate(plan, dict(preview, confirmation="invalid")) == "conflict"
            print("Link failure, changed inputs and invalid grant rejected", flush=True)
            page.get_by_text("核对出版稿与任务状态").click()
            authorize = page.get_by_text("授权将此版本写入本地发布目录")
            expect(authorize).to_be_visible(timeout=300000)
            page.get_by_text("查看构建页面 · 安全阅读版").click()
            frame = page.frame_locator("iframe")
            expect(frame.locator("body")).to_contain_text("ATELIER_PROOF_ONE")
            assert not frame.locator("script,a[href],img,form").count()
            assert not published.exists()
            authorize.click()
            expect(page.get_by_text("出版任务 · success")).to_be_visible(timeout=30000)
            assert published.read_bytes() == preview["document"].encode()
            assert gate(plan)["receipt"]
            print("Rendered review, human grant and receipt passed", flush=True)
            version = hashlib.sha256((source/path).read_bytes()).hexdigest()
            update = agent("propose_changes", source_id="demo", version=version, path=path,
                           body=body+"\nATELIER_PROOF_TWO\n")
            approve(update)
            # Automatic commits are off. Record the reviewed first write
            # locally before the next preflight requires a clean checkout.
            git(target, "add", "content/published/posts/atelier-proof.md")
            git(target, "commit", "-qm", "reviewed first edition")
            second = gate(update)
            assert "ATELIER_PROOF_TWO" in second["rendered"]
            assert "ATELIER_PROOF_TWO" not in published.read_text()
            assert gate(update, second)["status"] == "success"
            assert published.read_bytes() == second["document"].encode()
            git(target, "add", "content/published/posts/atelier-proof.md")
            git(target, "commit", "-qm", "reviewed revision")
            third = agent("propose_changes", source_id="demo",
                          version=hashlib.sha256((source/path).read_bytes()).hexdigest(),
                          path=path, body=body+"\nATELIER_PROOF_THREE\n")
            approve(third)
            proof3 = gate(third)
            assert "ATELIER_PROOF_THREE" in proof3["rendered"]
            # A normal Windows handle denies replacement, but permits reading.
            with published.open("rb"):
                assert gate(third, proof3)["status"] != "success"
                assert published.read_bytes() == second["document"].encode()
            assert invoke("retry_job", jobId=third["plan_id"])["status"] == "success"
            assert published.read_bytes() == proof3["document"].encode()
            assert gate(third)["receipt"]
            assert invoke("retry_job", jobId=third["plan_id"])["status"] == "success"
            assert not list(env_path for env_path in Path(tempfile.gettempdir()).glob("workbench-build-*")
                            if env_path.is_dir() and env_path not in initial_tasks)
            assert set((engine/".build").glob("workbench-build-*")) == initial_exports
            with sqlite3.connect(work/"workbench.sqlite3") as db:
                assert db.execute("SELECT count(*) FROM remote_mappings").fetchone()[0] == 1
                for item in (plan, update, third):
                    job = json.loads(db.execute("SELECT job_json FROM publish_jobs WHERE job_id=?",
                        [item["plan_id"]]).fetchone()[0])
                    proof = job["content"]["metadata"]["_garden_gate"]
                    assert proof["plan"] == item["plan_id"] and proof["engine"] == revision
                    assert len(proof["artifact"]) == 64 and job["status"] == "success"
            assert not errors and not git(target, "remote")
            assert not git(engine, "status", "--porcelain")
            print("Two revisions, recovery, cleanup and durable proof on one mapping passed", flush=True)
            browser.close()
    finally:
        proc.terminate()
        proc.wait(timeout=15)


if __name__ == "__main__":
    try:
        run()
    except Exception as error:
        # Tracebacks and browser diagnostics may contain content or private paths.
        trace = error.__traceback__
        while trace.tb_next and trace.tb_next.tb_frame.f_code.co_filename == __file__:
            trace = trace.tb_next
        raise SystemExit(f"Unified acceptance failed at line {trace.tb_lineno} ({type(error).__name__})") from None
