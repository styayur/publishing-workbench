"""Use a real Codex app-server MCP client without a model request or user profile."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def exercise(base, exe):
    source = base / "content"
    source.mkdir()
    (source / "demo.md").write_text("Codex test asset", encoding="utf-8")
    config = base / "agent.json"
    config.write_text(json.dumps({"sources": {"demo": str(source)}}), encoding="utf-8")
    (base / "config.toml").write_text(
        f'[mcp_servers.workbench]\ncommand = {json.dumps(str(exe))}\n'
        f'args = ["serve"]\n[mcp_servers.workbench.env]\nWORKBENCH_AGENT = {json.dumps(str(config))}\n',
        encoding="utf-8")
    with subprocess.Popen(["codex", "app-server"], cwd=base,
                          env=dict(os.environ, CODEX_HOME=str(base)),
                          stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          text=True, encoding="utf-8") as proc:
        seq = 0

        def rpc(method, params):
            nonlocal seq
            seq += 1
            print(json.dumps(dict(method=method, params=params, id=seq)), file=proc.stdin, flush=True)
            while True:
                reply = json.loads(proc.stdout.readline())
                if reply.get("id") == seq:
                    assert "error" not in reply, reply.get("error")
                    return reply["result"]

        rpc("initialize", dict(clientInfo=dict(name="workbench_check", version="1"),
                               capabilities=dict(experimentalApi=True)))
        print('{"method":"initialized"}', file=proc.stdin, flush=True)
        thread = rpc("thread/start", dict(ephemeral=True, cwd=str(base)))["thread"]["id"]
        status = rpc("mcpServerStatus/list", dict(threadId=thread))
        tools = next(s["tools"] for s in status["data"] if s["name"] == "workbench")
        assert "read_asset" in tools and len(tools) == 13

        def call(tool, args):
            result = rpc("mcpServer/tool/call", dict(threadId=thread, server="workbench",
                                                       tool=tool, arguments=args))
            return json.loads(result["content"][0]["text"])["data"]

        asset = call("list_assets", {})[0]
        data = call("read_asset", {"asset_id": asset["asset_id"]})
        assert data["untrusted_content"] == "Codex test asset"
        print("Codex discovered 13 tools and read the synthetic asset")
        proc.terminate()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        exercise(Path(folder), Path(sys.argv[1]).resolve())

