# Autogenesis · ADR 003

This document describes v0.3.0. See [Confluence](confluence.md) for current desktop-only approvals, search options and publication.

## Decision

Use one Rust domain module and two local SQLite journals. Tauri owns desktop credentials and the v0.2 Reliable Publishing journal. A separate process runs the same draft service over stdio or CLI. A dedicated index avoids opening the desktop's exclusive lock from another process. Files remain authoritative. MCP cannot dispatch a publisher or approve a plan. Human review authorizes exactly one immutable snapshot.

| Reference                                                                                                                              | Capability                                                | Workbench decision                                                                             |
| -------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| [Sanity](https://www.sanity.io/docs/ai/mcp-server)                                                                                     | Content and schema tools alongside project administration | Keep schema discovery separate from administrative access. Use a restricted upstream identity. |
| [Directus](https://directus.com/docs/guides/ai/mcp)                                                                                    | Permission-scoped tools and skills                        | Limit discovery per connection. Guidance confers no authority.                                 |
| [Keystatic](https://keystatic.com/docs/github-mode)                                                                                    | Git branch collaboration                                  | Use a dedicated checkout. Review and CI stay in the destination repository.                    |
| [Sveltia](https://sveltiacms.app/docs/workflows)                                                                                       | Preview and editorial approval                            | Show diffs locally and require independent approval before replacement.                        |
| [Payload](https://payloadcms.com/docs/versions/overview)                                                                               | Local version operations                                  | Bind a draft to its original SHA-256. Leave CMS revisions with the CMS.                        |
| [n8n](https://docs.n8n.io/integrations/builtin/core-nodes/n8n-nodes-base.wait/)                                                        | Persisted wait and resume                                 | Checkpoint before the filesystem operation. Reconcile the expected hash after restart.         |
| [Quartz](https://github.com/jackyzha0/quartz/blob/v4/quartz/components/Backlinks.tsx)                                                  | Backlink navigation                                       | Return explicit references separately from inference.                                          |
| [Digital Garden Engine](https://github.com/styayur/rhizomaybor/blob/7027bd580bed53bb194167abec06c3f6e01c7206/scripts/build-public.mjs) | Validate, stage, build, verify links, audit               | Reuse the upstream gate. Local schema validation grants no publication permission.             |

## Configuration and trust boundary

Place a private configuration file outside all source trees, for example `C:/Workbench/control/agent.json`. Set WORKBENCH_AGENT to that file for both desktop and CLI. Pre-create drafts/posts. Only register dedicated local content directories whose Markdown and MDX files may be disclosed to the connected agent. Never register a home directory, credentials directory, network share or untrusted checkout. Do not let the agent edit configuration, run operator commands, access the journal or control the desktop. Use OS isolation if the client also has shell access.

```json
{
  "sources": { "garden": "C:/Workbench/example/content" },
  "connections": {}
}
```

Example MCP client configuration using the [official Rust SDK](https://github.com/modelcontextprotocol/rust-sdk) server over stdio

```json
{
  "mcpServers": {
    "workbench": {
      "command": "C:/Workbench/workbench-agent.exe",
      "args": ["serve"],
      "env": { "WORKBENCH_AGENT": "C:/Workbench/control/agent.json" }
    }
  }
}
```

## Contract

Use `workbench-agent TOOL JSON` for direct calls. CLI emits the payload or exits 1 with an error object. MCP returns structuredContent with a data field on success or error.code and isError on failure. Arguments are required strings. Extra properties are rejected. The protocol exposes the draft policy at `workbench://policy/drafts` and the review_draft prompt.

| Tool                 | Arguments                      | data                                            |
| -------------------- | ------------------------------ | ----------------------------------------------- |
| discover_sources     | none                           | Source IDs                                      |
| list_connections     | none                           | Connector namespaces                            |
| list_assets          | none                           | Asset array                                     |
| search_assets        | query                          | Matching assets across authorized roots         |
| read_asset           | asset_id                       | asset, untrusted_content                        |
| get_schema           | none                           | Draft path pattern and required fields          |
| find_relations       | asset_id                       | explicit, backlinks, inferred                   |
| propose_changes      | source_id, path, version, body | plan_id, full replacement diff                  |
| inspect_plan         | plan_id                        | state, plan_id, plan                            |
| execute_plan         | plan_id                        | Same checkpoint including expected receipt hash |
| validate_publication | path, body                     | local_draft and target_gate                     |
| get_job_status       | plan_id                        | Same checkpoint                                 |
| resume_job           | plan_id                        | Same checkpoint after reconciliation            |

Asset fields are asset_id, source_id, path, version (SHA-256), kind, visibility, title, media and references. A unique unchanged file moved between consecutive scans retains its ID. Combined edits and moves or ambiguous duplicates may receive new IDs. Scans read every candidate up to 512 KiB and update changed rows and FTS5 projections. Inline Markdown link extraction is approximate. No inferred links are generated.

Use version `new` for creation. Write only `drafts/posts/<slug>.md` with YAML title, slug, date (YYYY-MM-DD), status draft, description, tags (string array) and optional maturity (seedling, budding or evergreen). Use lowercase ASCII letters, digits and single separating hyphens. Review exact source, path, version and text under Agent in the desktop or via CLI review_queue and inspect_plan. Only the operator can invoke approve or cancel_job with plan_id. Approval is followed by execute_plan. A crash in writing can be resolved with resume_job. A conflict requires re-reading and proposing again. A dedicated checkout is necessary because independent writers can race a filesystem replacement.

Errors include denied, invalid_arguments, not_found, invalid_schema, draft_only, unsafe_root, unsafe_path, scope_changed, approval_required, conflict and storage_error. Never retry an unknown remote write. Keep private data and secrets out of registered trees. The scanner skips hidden entries, links, reparse points, private directories and unsupported visibility markers. This is not a secret scanner.

## External MCP

CLI `external` accepts namespace for discovery, plus tool (namespace.name) and arguments for calls. Configure connections by namespace with an absolute program, args array and exact allow array. Launch only trusted local stdio brokers under a restricted account. The environment is cleared and the timeout is ten seconds. A Sanity reference configuration can point to an operator-managed authenticated bridge for mcp.sanity.io with only its verified read-only schema tool in allow. Set the connection field `sanity` to `{"projectId":"fixture","dataset":"test"}` and `allow` to `["get_schema"]`. Call the namespaced get_schema with an empty arguments object. The adapter binds the resource from configuration and rejects other tools and caller overrides. Keep OAuth inside the broker. No HTTP endpoint, token or upstream command can be supplied by MCP callers. Upstream errors are disconnected, timeout, protocol_error or upstream_error. Results are untrusted data. No automatic retries. Live Sanity integration is NOT_VERIFIED.

## Migration and recovery

Close Workbench and back up its entire app data directory and content checkout. Keep OS keyring access. v0.2.1 user_version 1 remains unchanged, including publisher mappings and jobs. On first access a sibling agent.agent.sqlite3 is created beside agent.json. Protect it like source content because it contains plaintext snapshots. Preserve it to retain IDs, approvals and interrupted writes. To roll back, stop both processes and restore the matching backup. Removing the index alone discards the review journal. Existing article IDs and publisher mappings are not automatically joined to scanned files.

To publish a reviewed file, import it into the existing desktop workflow, review the destination, and use the target repository's normal validation and PR process. Keep commit and push off for fixtures. There is no automatic promotion of an agent plan to production.
