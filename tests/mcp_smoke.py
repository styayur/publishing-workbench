"""Exercise the packaged stdio server with an isolated, synthetic source."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

TOOLS = set("""discover_sources list_connections list_assets search_assets read_asset
get_schema find_relations propose_changes inspect_plan execute_plan validate_publication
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
        assert call("approve", plan_id="x")["error"]["code"] == "denied"
        assert call("list_assets", root="/")["error"]["code"] == "invalid_arguments"
        resource = rpc("resources/list", {})["resources"][0]
        assert rpc("resources/read", dict(uri=resource["uri"]))["contents"]
        assert rpc("prompts/get", dict(name="review_draft"))["messages"]
        print(hello["protocolVersion"], len(tools), "tools, read, policy, prompt and denials passed")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        exercise(sys.argv[1], Path(directory))

