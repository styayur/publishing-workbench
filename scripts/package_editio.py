"""Stage a new release from the exact successful tag run. No tag or upload mutations."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import zipfile
from release_gate import REPO, api, require, run_for, verify


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def collect(root, build, name):
    artifacts = api(f"actions/runs/{build['id']}/artifacts?per_page=100")["artifacts"]
    entries = [a for a in artifacts if a["name"] == name and not a["expired"]]
    require(len(entries) == 1, "Expected one unexpired " + name)
    item = entries[0]
    require(item["workflow_run"]["head_sha"] == build["head_sha"], "Artifact commit mismatch")
    archive = root/(name + ".zip")
    with archive.open("xb") as f:
        subprocess.run(["gh", "api", f"repos/{REPO}/actions/artifacts/{item['id']}/zip"], stdout=f, check=True)
    require("sha256:"+digest(archive) == item["digest"], "CI archive digest mismatch")
    return archive


def unpack(archive, required):
    with zipfile.ZipFile(archive) as z:
        names = [n for n in z.namelist() if not n.endswith("/")]
        require(len(set(names)) == len(names) and z.testzip() is None, "Invalid CI archive")
        require(all(not n.startswith("/") and "\\" not in n and ":" not in n and
                    not set(n.split("/")).intersection({".", "..", ""}) for n in names), "Unsafe member")
        require(required <= set(names), "CI archive incomplete")
        return {n: z.read(n) for n in names}


def package(root):
    require(not subprocess.check_output(["git", "status", "--porcelain"]), "Dirty release tree")
    verify(argparse.Namespace(stage="draft"))
    tag = "v"+json.loads(Path("package.json").read_bytes())["version"]
    sha = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    build = run_for(sha, tag)
    root.mkdir(parents=True, exist_ok=False)
    assets = root/"assets"
    assets.mkdir()
    native, web, notices = [collect(root, build, n) for n in ("suseng-windows", "suseng-web", "dependency-notices")]
    bins = unpack(native, {"suseng.exe", "workbench-agent.exe"})
    require(len(bins) == 2, "Inspect unexpected binaries")
    www = unpack(web, {"index.html", "manifest.webmanifest", "sw.js", "mark.svg", "icon-192.png", "icon-512.png"})
    require(all(n in {"index.html", "manifest.webmanifest", "sw.js", "mark.svg", "icon-192.png", "icon-512.png"}
                or (n.startswith("assets/") and n.endswith((".css", ".js"))) for n in www), "Unexpected Web asset")
    dependencies = unpack(notices, {"third-party-licenses.json", "dependency-license-texts.zip"})
    require(len(dependencies) == 2, "Inspect unexpected notice files")
    provenance = f"Suseng {tag} — Editio\n{sha}\n{build['html_url']}\nWindows x64 unsigned\n"
    provenance += "".join(f"{digest(a)}  {a.name}\n" for a in (native, web, notices))
    common = {n: Path(n).read_bytes() for n in ("LICENSE", "LICENSE-CONTENT", "NOTICE", "THIRD_PARTY.md")}
    common.update(dependencies)
    common["PROVENANCE.txt"] = provenance.encode()
    for name, data in {**common, **bins}.items():
        (assets/name).write_bytes(data)
    docs = {name: Path(name).read_bytes() for name in ["README.md","README.zh-CN.md","CHANGELOG.md","skills/workbench/SKILL.md",
        "docs/release-v0.5.0.md","docs/release-v0.4.2.md","docs/confluence.md","docs/autogenesis.md","docs/UNIFIED_SITE.md","docs/release-gates.md","docs/reliability.md"]}
    for kind, payload in [("windows-x64", {**bins, **docs}), ("web", www)]:
        with zipfile.ZipFile(assets/f"suseng-{tag}-{kind}.zip", "x", zipfile.ZIP_DEFLATED, compresslevel=9) as out:
            for name, data in sorted({**payload, **common}.items()):
                out.writestr(name, data)
    require((assets/f"suseng-{tag}-windows-x64.zip").stat().st_size <= 13828704, "Windows size gate failed")
    source = assets/f"suseng-{tag}-source.zip"
    subprocess.run(["git", "archive", "--format=zip", "--prefix=suseng-"+tag+"/", "-o", str(source), tag],check=True)
    with zipfile.ZipFile(source) as z:
        require(z.comment.decode()==sha and not z.testzip(), "Source zip does not identify release commit")
    sums = "".join(f"{digest(f)}  {f.name}\n" for f in sorted(assets.iterdir()))
    (assets/"SHA256SUMS").write_bytes(sums.encode())
    print(provenance, sums)


if __name__ == "__main__":
    parser=argparse.ArgumentParser()
    parser.add_argument("output",type=Path)
    package(parser.parse_args().output.resolve())
