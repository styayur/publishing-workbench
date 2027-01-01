# Suseng

A lightweight, local-first editorial workspace for independent publishing. Schedule writing and review, keep translations together and build an independent static site from Markdown.

[简体中文](README.zh-CN.md) · [Latest stable release](https://github.com/styayur/suseng/releases/latest) · [Editio guide](docs/release-v0.5.0.md) · [Legacy 0.4.2](docs/release-v0.4.2.md)

![Schedule and two language editions in Chromium on Windows](docs/assets/schedule.png)

## Start with a date

1. Choose a day in 日程 and create a work. Write Markdown and check each pane’s save status. Open 作品详情 for the work number, language, collection, summary, slug and dates. Planning never dispatches a job.
2. Add a translation with ＋ 译本. Each edition has its own revisions and stable article ID. Browse collections under 作品 or use Ctrl+K for full text search.
3. Import Markdown, MDX, legacy JSON or a Suseng backup from the menu. JSON preserves IDs. Back up frequently. Clearing browser site data removes local drafts. There is no cloud sync.
4. On Windows compare the ZIP against SHA256SUMS, extract it and run the unsigned suseng.exe with WebView2 installed. Save Git Content with a separate clean checkout and automatic commit and push off. Pin a trusted [Unified Site](docs/UNIFIED_SITE.md) engine.
5. Under 出版审校 inspect the built page, destination and diff before granting a local write. The reading preview only renders a draft. Check the receipt and local file, then commit manually before the next article. [Digital Garden](docs/confluence.md) and CMS targets remain under extensions. [Agent](docs/autogenesis.md) draft approval and publication are separate decisions.

## Adapters and recovery

| Adapter                 | Supported operations                   | Boundary                                                                                           |
| ----------------------- | -------------------------------------- | -------------------------------------------------------------------------------------------------- |
| WordPress               | Draft, publish, update, assets         | Application Password; uncertain receipts need reconciliation; no strong concurrent-edit lock       |
| WeChat Official Account | Draft, update, assets                  | Account permissions/IP allowlist required; no mass sending, publish, delete or scheduling          |
| Generic REST            | Draft, publish, configured update      | `update_endpoint` is required for update; no generic asset upload protocol                         |
| Git Content             | Draft, publish, update, delete, assets | Commit/push off by default; validates ownership and working-tree conflicts; no reset or force push |

No adapter supports scheduling. The [Chinese reference](README.zh-CN.md#extension-api) preserves the full capability matrix and adapter options; [examples](examples) contain non-secret configuration.

Jobs record transform, asset/cover upload, remote create/update, mapping and completion. Retries retain successful receipts. A timeout or missing receipt can mean the remote write already happened: `needs_reconciliation` blocks blind creation. Arbitrary remote APIs cannot be guaranteed to execute exactly once. Git recovery uses persisted file transactions; REST retry safety depends on the configured server honoring its idempotency contract. See [reliability details](docs/reliability.md).

## Architecture

<!-- architecture:overview:start -->

```mermaid
flowchart TB
  subgraph webview[React / TypeScript WebView]
    Schedule[Schedule / Works / Search] --> Editor[Edition and Canonical Content]
    Schedule -->|browser only| Local[(IndexedDB)]
    Editor -->|browser only| Local
    Shell[Service worker] -->|allowlisted application files| Cache[(Cache Storage)]
  end
  subgraph rust[Rust desktop process]
    IPC[Tauri commands]
    Core[ReliablePublishing]
    Transform[Publisher transform and asset snapshot]
    Ext[Built-in Publisher adapters]
    DB[(SQLite journal / mappings / assets)]
    Keys[(OS keyring)]
    IPC --> Core
    IPC -->|edition revisions / recovery| DB
    IPC -->|review| Build[Isolated pinned site builder]
    Core --> Transform --> Ext
    Core <-->|checkpoints and resume| DB
    Keys --> IPC
  end
  Editor -->|invoke / serialized Content| IPC
  Ext -->|HTTPS API| Remote[WordPress / WeChat / Generic REST]
  Ext -->|file transaction; optional Git commit and push| Repo[(Local content repository)]
  Ext -->|receipt| Core
```

<!-- architecture:overview:end -->

The desktop dispatch enters `ReliablePublishing::start`, which selects a Rust `Publisher` and performs transformation. The registry uses in-process traits, not dynamic plugin processes. SQLite holds jobs, checkpoints, mappings and asset receipts; OS keyring holds credentials. See [source evidence and diagram verification](docs/architecture/README.md).

Git Content writes through a guarded local transaction and can optionally commit/push. Any resulting site CI belongs to the destination repository. The workbench does not run Wrangler or bypass a site's publication gate; the [recorded local integration validation](docs/validation-v0.2.md) is distinct from a production deployment.

## Build from source

Before upgrading, stop the app and Agent and back up both together with your content checkouts. See the [upgrade and rollback guide](docs/release-v0.5.0.md).

To develop from source, install Node.js 22+, stable Rust and Git. Windows also needs Microsoft C++ Build Tools and WebView2 Runtime. See [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for platform dependencies; native execution has been verified only on Windows for v0.5.0.

```sh
git clone https://github.com/styayur/suseng.git
cd suseng
npm ci
npm run tauri -- dev
```

For the web client, run `npm run build` and serve `dist/` on a dedicated HTTPS origin or localhost. The development server does not install the offline shell. Credentials, SQLite, Git and publishing require the desktop Rust process.

## Testing and platform support

Run from the repository root:

```sh
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm test
npm run lint
npm run build
npm run tauri -- build
```

[Workbench checks](https://github.com/styayur/suseng/actions/workflows/ci.yml) runs these on Windows. The portable binary is emitted under `src-tauri/target/release/`; bundling is disabled. macOS/Linux source builds require their own platform validation. The separate architecture workflow checks source evidence and diagram rendering.

## Local data and limitations

SQLite, its WAL/lock files and asset cache live in app data under `dev.styayur.publishing-workbench`. `WORKBENCH_DATA_DIR` selects an isolated data directory for tests/portable setups; credentials remain in OS keyring. Back up data and snapshots together. Original v0.1 data is retained during import; unknown newer database versions are rejected.

Content and image snapshots on local disk are not additionally encrypted. Credentials are kept out of SQLite/Git, but users must still protect local data and review material before sharing reports. Requests allow HTTPS or loopback HTTP without following redirects. The Git adapter does not execute MDX, while a destination site's build may execute trusted MDX content.

Current limits include unsigned Windows binaries, no auto-update, process/platform integration requiring independent validation, and no universal exactly-once remote operation guarantee. Recovery and destination-specific behavior are detailed in the [reference](README.zh-CN.md) and [reliability guide](docs/reliability.md).

## Contributing and next work

Use [Issues](https://github.com/styayur/suseng/issues) for redacted reproductions, including version, adapter and failed step. Run applicable checks for a PR and identify untested integrations. Keep databases, article snapshots and credentials out of commits. [Releases](https://github.com/styayur/suseng/releases) and the reliability guide distinguish implemented behavior from remaining work.

## License

First-party application code, built-in adapters, tests and code examples use [AGPL-3.0-only](LICENSE). README, documentation and original example prose use [CC BY 4.0](LICENSE-CONTENT). Third-party components keep their own terms in [THIRD_PARTY.md](THIRD_PARTY.md) and [NOTICE](NOTICE). Digital Garden Engine is an external compatibility target; its code is not copied or relicensed. See the [portfolio license policy](https://github.com/styayur/styayur/blob/main/LICENSE_POLICY.md).
