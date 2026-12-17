"""Fail closed on wrong refs, stale CI runs, or incomplete draft assets."""
import argparse
import hashlib
import json
import subprocess
import time
from pathlib import Path

REPO = "styayur/publishing-workbench"


def api(path):
    for attempt in range(5):
        result = subprocess.run(["gh", "api", f"repos/{REPO}/{path}"], capture_output=True)
        if result.returncode == 0:
            return json.loads(result.stdout)
        time.sleep(attempt + 1)
    raise SystemExit("GitHub verification unavailable")


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def run_for(sha, ref):
    runs = api(f"actions/workflows/ci.yml/runs?head_sha={sha}&event=push&per_page=100")
    match = max((run for run in runs["workflow_runs"] if run["head_branch"] == ref
                 and run["head_sha"] == sha and run["event"] == "push"),
                key=lambda run: run["id"], default=None)
    require(match and match["status"] == "completed" and match["conclusion"] == "success",
            f"{ref} needs a successful push run for {sha}")
    print(ref, match["html_url"], match["updated_at"])
    return match


def verify(args):
    tag = "v" + json.loads(Path("package.json").read_bytes())["version"]
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    require(api("git/ref/heads/main")["object"]["sha"] == sha, "HEAD must equal main")
    main = run_for(sha, "main")
    if args.stage == "tag":
        require(not any(r["ref"] == "refs/tags/"+tag for r in api("git/matching-refs/tags/"+tag)),
                "Tag exists")
        return
    require(api("commits/"+tag)["sha"] == sha, "Tag mismatch")
    build = run_for(sha, tag)
    require(main["updated_at"] <= build["created_at"], "Tag build predates main success")
    if args.stage == "draft":
        return
    draft = next(r for r in api("releases?per_page=100") if r["tag_name"] == tag)
    require(draft["draft"] and not draft["prerelease"] and draft["target_commitish"] == sha,
            "Wrong draft")
    files = {p.name: p for p in args.assets.iterdir() if p.is_file()}
    expected = {"LICENSE", "LICENSE-CONTENT", "NOTICE", "THIRD_PARTY.md", "SHA256SUMS",
                "PROVENANCE.txt", "third-party-licenses.json", "dependency-license-texts.zip",
                "publishing-workbench.exe", "workbench-agent.exe",
                f"publishing-workbench-{tag}-source.zip", f"publishing-workbench-{tag}-windows-x64.zip"}
    require(set(files) == expected == {a["name"] for a in draft["assets"]}, "Asset set mismatch")
    sums = {name: digest for digest, name in
            (line.split() for line in files["SHA256SUMS"].read_text().splitlines())}
    require(set(sums) == expected - {"SHA256SUMS"}, "Incomplete checksums")
    for asset in draft["assets"]:
        name = asset["name"]
        digest = hashlib.sha256(files[name].read_bytes()).hexdigest()
        require(asset["state"] == "uploaded" and asset["digest"] == "sha256:"+digest and
                (name == "SHA256SUMS" or digest == sums[name]), "Digest mismatch: "+name)
    provenance = files["PROVENANCE.txt"].read_text()
    require(sha in provenance and build["html_url"] in provenance, "Wrong build provenance")
    print("Verified", tag, sha, len(files))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("stage", choices=["tag", "draft", "publish"])
    parser.add_argument("--assets", type=Path)
    verify(parser.parse_args())
