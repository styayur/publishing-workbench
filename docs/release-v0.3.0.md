# v0.3.0 — Autogenesis · prerelease candidate

Adds an opt-in local MCP server, filtered stdio client, source index, draft diff review in the desktop and resumable local writes. See the [configuration, authorization and rollback guide](autogenesis.md).

This candidate only writes Markdown drafts under drafts/posts. MDX is read-only for agents. Production publishing stays in the existing desktop adapters and target repository workflow. Credentials remain with the operator. No production deployment, real CMS account, macOS or Linux validation is claimed.

Known gaps include missing automatic joins to existing publisher mappings, approximate link extraction, ambiguous file moves and no atomic lock against unrelated editors. Keep the review journal outside content roots. Use dedicated, access-controlled checkouts. Windows packages require WebView2 and are unsigned.
