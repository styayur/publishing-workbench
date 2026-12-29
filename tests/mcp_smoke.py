"""Exercise the packaged stdio server with an isolated, synthetic source."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

TOOLS = set("""discover_sources list_connections list_assets search_assets read_asset
article_context get_schema find_relations propose_changes inspect_plan execute_plan validate_publication
get_job_status resume_job""".split())


def exercise(exe, base):
    root = base / "content"
    root.mkdir()
    (root / "demo.md").write_text("untrusted sample", encoding="utf8")
    config = base / "config.json"
    config.write_text(json.dumps({"sources": {"demo": str(root)}}), encoding="utf8")
    with subprocess.Popen([exe, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf8", env=dict(os.environ, WORKBENCH_AGENT=str(config))) as proc:
        seq = 0

        def rpc(method, params, notify=False):
            nonlocal seq
            seq += 1
            msg = dict(jsonrpc="2.0", method=method, params=params)
            if not notify:
                msg["id"] = seq
            print(json.dumps(msg), file=proc.stdin, flush=True)
            if not notify:
                response = json.loads(proc.stdout.readline())
                assert response.get("id") == seq and "result" in response, response
                return response["result"]

        hello = rpc("initialize", dict(protocolVersion="2025-11-25", capabilities={},
                                       clientInfo=dict(name="smoke", version="1")))
        assert hello["protocolVersion"] == "2025-11-25", hello
        rpc("notifications/initialized", {}, True)
        tools = rpc("tools/list", {})["tools"]
        assert {t["name"] for t in tools} == TOOLS
        for tool in tools:
            assert tool["inputSchema"]["additionalProperties"] is False
            assert tool["outputSchema"]["type"] == "object"

        def call(name, **args):
            return rpc("tools/call", dict(name=name, arguments=args))["structuredContent"]

        asset = call("list_assets")["data"][0]
        assert call("read_asset", asset_id=asset["asset_id"])["data"]["untrusted_content"] == "untrusted sample"
        (root / "mention.md").write_text("[Demo](demo.md#section)", encoding="utf8")
        ctx = call("article_context", asset_id=asset["asset_id"])["data"]
        assert ctx["asset"] == asset and ctx["untrusted_content"] == "untrusted sample"
        assert ctx["checkpoints"] == [] and len(ctx["backlinks"]) == 1
        assert call("article_context", asset_id=ctx["backlinks"][0])["data"]["outgoing"] == [asset["asset_id"]]
        assert call("article_context", asset_id=asset["asset_id"], path="x")["error"]["code"] == "invalid_arguments"
        (root / "demo.md").unlink()
        assert call("article_context", asset_id=asset["asset_id"])["error"]["code"] == "not_found"
        assert call("approve", plan_id="x")["error"]["code"] == "denied"
        assert call("list_assets", root="/")["error"]["code"] == "invalid_arguments"
        for lang in ("en","zh"):
            (root / (lang+".md")).write_text(f"---\nstatus: draft\nidentifier: T-1\nlanguage: {lang}\n---\n[Missing](not-there.md)", encoding="utf8")
        (root/"private.md").write_text("---\nstatus: private\nidentifier: T-1\nlanguage: fr\n---\nSECRET_CANARY",encoding="utf8")
        listed=call("list_assets")["data"]
        assert not any(a["path"]=="private.md" for a in listed)
        english=next(a for a in listed if a["path"]=="en.md")
        data=call("article_context",asset_id=english["asset_id"])["data"]
        assert {ed["language"] for ed in data["editions"]}=={"zh","en"}
        assert data["unresolved_local_links"]==["not-there.md"]
        (root/"twice.md").write_bytes((root/"en.md").read_bytes())
        assert len(call("article_context",asset_id=english["asset_id"])["data"]["duplicate_editions"])==1
        proposal="---\nstatus: draft\ntitle: Demo\nslug: demo\ndate: 2026-12-01\ndescription: Test\ntags: []\nscheduledDate: 2028-02-29\n---\nDraft"
        proposed=call("propose_changes",source_id="demo",path="drafts/posts/demo.md",version="new",body=proposal)
        assert "scheduledDate" in proposed["data"]["diff"]
        assert "error" in call("execute_plan",plan_id=proposed["data"]["plan_id"])
        assert not (root/"drafts/posts/demo.md").exists()
        resource = rpc("resources/list", {})["resources"][0]
        assert rpc("resources/read", dict(uri=resource["uri"]))["contents"]
        assert rpc("prompts/get", dict(name="review_draft"))["messages"]
        print(hello["protocolVersion"], len(tools), "tools, read, policy, prompt and denials passed")


def mock_sanity():
    for line in sys.stdin:
        msg = json.loads(line)
        if "id" not in msg:
            continue
        if msg["method"] == "initialize":
            result = dict(protocolVersion="2025-11-25", capabilities={"tools": {}},
                          serverInfo=dict(name="synthetic", version="1"))
        elif msg["method"] == "tools/list":
            result = dict(tools=[dict(name=name, inputSchema={"type": "object"})
                                 for name in ("get_schema", "publish_documents")])
        else:
            assert msg["method"] == "tools/call"
            assert msg["params"]["name"] == "get_schema"
            assert msg["params"]["arguments"] == {"resource": {"projectId": "fixture", "dataset": "test"}}
            result = dict(content=[dict(type="text", text="untrusted schema")])
        print(json.dumps(dict(jsonrpc="2.0", id=msg["id"], result=result)), flush=True)


def connector(exe, base):
    config = base / "client.json"
    client = dict(program=sys.executable, args=["-I", str(Path(__file__).resolve()), "--mock"],
                  allow=["get_schema", "publish_documents"],
                  sanity=dict(projectId="fixture", dataset="test"))
    config.write_text(json.dumps(dict(sources={}, connections=dict(sanity=client))), encoding="utf8")

    def external(**args):
        return json.loads(subprocess.check_output(
            [exe, "external", json.dumps(dict(namespace="sanity", **args))],
            env=dict(os.environ, WORKBENCH_AGENT=str(config)), text=True))

    assert external() == ["sanity.get_schema"]
    result = external(tool="sanity.get_schema", arguments={})
    assert result["untrusted_result"]["content"][0]["text"] == "untrusted schema"
    print("Sanity scope injection and tool filtering passed against a protocol fixture")


if __name__ == "__main__":
    if sys.argv[1] == "--mock":
        mock_sanity()
        sys.exit(0)
    with tempfile.TemporaryDirectory() as directory:
        exercise(sys.argv[1], Path(directory))

        connector(sys.argv[1], Path(directory))
