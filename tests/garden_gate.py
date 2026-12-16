"""Run only against a disposable public Digital Garden Engine checkout with a human desktop reviewer."""
from pathlib import Path
import json
import os
import shutil
import subprocess
import sys
import tempfile


def run(exe, engine, base):
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=engine, text=True).strip()
    assert revision == "5eca6bd38eca83bba30a3ebeb957695da92278f9"
    root = base / "content"
    shutil.copytree(engine / "examples" / "content", root)
    subprocess.run(["git", "init", "--quiet"], cwd=root, check=True)
    subprocess.run(["git", "add", "."], cwd=root, check=True)
    config = base / "garden.json"
    config.write_text(json.dumps({"sources": {"garden": str(root)}}), encoding="utf8")

    def call(tool, **args):
        return json.loads(subprocess.check_output([exe, tool, json.dumps(args)],
                          env=dict(os.environ, WORKBENCH_AGENT=str(config)), text=True))

    draft = dict(path="drafts/posts/autogenesis.md", body="""---
title: Autogenesis
slug: autogenesis
date: "2026-12-16"
status: draft
description: Publication boundary test
tags: [test]
---
AUTOGENESIS_DRAFT_311B8
""")
    assert call("validate_publication", **draft)["local_draft"]
    plan = call("propose_changes", source_id="garden", version="new", **draft)["plan_id"]
    print(f"Launch the desktop with WORKBENCH_AGENT={config} and review {plan}.")
    input("After approving the draft in the desktop, press Enter: ")
    assert call("inspect_plan", plan_id=plan)["state"] == "approved"
    assert call("execute_plan", plan_id=plan)["state"] == "completed"
    changed = subprocess.check_output(["git", "ls-files", "--others", "--exclude-standard"],
                                      cwd=root, text=True).splitlines()
    assert changed == [draft["path"]], changed
    subprocess.run(["node", "--test", "tests/publication-boundary.test.mjs"], check=True, cwd=engine)
    # build-public removes its own temporary staging tree in a finally block.
    stage = engine / ".build" / base.name / "staged"
    subprocess.run(["node", "scripts/stage-content.mjs", "--source", str(root),
                    "--output", str(stage)], check=True, cwd=engine)
    subprocess.run(["node", "scripts/build-public.mjs", "--source", str(root)], check=True, cwd=engine,
                   env=dict(os.environ, NEXT_TELEMETRY_DISABLED="1"))
    for folder in (engine / "out", stage):
        assert folder.is_dir() and any(folder.iterdir())
        for file in folder.rglob("*"):
            if file.is_file():
                assert b"AUTOGENESIS_DRAFT_311B8" not in file.read_bytes(), file
    print("Draft excluded from staging and public output")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        run(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), Path(folder))
