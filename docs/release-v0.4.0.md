# Publishing Workbench v0.4.0 — Atelier（工坊）

Windows x64 portable, unsigned. Check the [release page](https://github.com/styayur/publishing-workbench/releases) for published binaries and checksums.

## Write and review

- Start in Editor. The split view renders Markdown locally without external media, scripts or MDX execution. Collapse the pane to focus. Open 文章属性 for metadata, path import and article identity. Use Preview for the target transform and image resolution.
- Configure [authorized roots](autogenesis.md) and refresh Agent. To share a Writing draft, choose 从 Editor 创建独立草稿, select a source and confirm. This creates a **separate** proposal visible to that source’s agents. Check for sensitive data in the text. Only the title, slug, date (today if absent), description, tags and body are copied. The desktop article keeps its own ID. No overwrite or automatic linking.
- Review the exact diff. Approving a draft permits a separate apply within 15 minutes. Find the applied draft in 内容资产, search its full text or follow a backlink. Edit the complete Markdown with front matter and submit another proposal. A changed base requires a fresh read. Unsaved revisions live only in memory. MDX stays read-only here.
- Agents can call `article_context` with `asset_id`. The result includes the current asset, untrusted_content, incoming backlinks, outgoing file links, representations sharing the article ID and up to 20 matching checkpoints. Link lists contain asset IDs. Cite source, path and SHA-256. Refresh before proposing. Checkpoints refer to the draft journal, never to deployment. Publication, approval and identity changes remain outside MCP.

## Garden and recovery

Follow [Confluence](confluence.md) with the same pinned engine. Run npm ci in the isolated engine. Atelier checks Next.js versions against the committed and installed lockfiles and binds the installed inventory digest to confirmation. This detects drift, but does not authenticate all installed bytes. Build timeout is five minutes, independent of the five-minute authorization window. Check for leftover child processes before retrying. The reading view comes from the audited HTML with executable content, links, images and site styles removed. Inspect the publication source before authorizing a local write.

No journal schema or credential migration. Close all clients, back up the complete profile, configuration, agent journal, roots and checkouts together, and retain keyring access. For rollback preserve the new set, restore the stopped backup to its original paths and reconcile actual destinations before retry. Use `python tests/portable_upgrade.py OLD_BIN_DIR NEW_BIN_DIR` on Windows with Python Playwright for a disposable rehearsal. Never restore a database to undo a remote publication.

The writing surface draws on [MarkText](https://github.com/marktext/marktext), the review queue on [Decap editorial workflows](https://decapcms.org/docs/editorial-workflows/) and the relationship view on [Quartz backlinks](https://quartz.jzhao.xyz/features/backlinks). The [Rhizomaybor build](https://github.com/styayur/rhizomaybor/tree/5eca6bd38eca83bba30a3ebeb957695da92278f9) remains external.

## Windows verification

Use Python Playwright with both binaries in the same directory. Set WORKBENCH_TEST_BIN to that directory for CI downloads. Run `python tests/native_smoke.py ENGINE PUBLIC_HTML_DIRECTORY` with a dedicated disposable engine. The optional second directory contains public HTML only, named en-example.html or zh-example.html. Paragraphs and headings inside main are converted to text with synthetic metadata, indexed as a separate source and built alongside the test article. The test checks each output page and the complete link and artifact audits. No production account or private checkout is used.

The Windows acceptance run on the application tree at 17de9d6 used eight bilingual public page samples. It exercised a broken link, invalid and stale grants, interrupted replacement, concurrent proposals and an approved revision. The final local export checked 790 links and audited 752 files. The old Unified Site test requires a separately supplied checkout and is excluded from this result. No live CMS calls or production publication were tested.
