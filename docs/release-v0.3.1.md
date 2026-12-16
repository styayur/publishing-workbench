# Publishing Workbench v0.3.1 — Confluence

**Windows x64 prerelease. Unsigned.** This preview connects a reviewed Markdown draft to one isolated Git publication. Review the [operator and migration guide](confluence.md) before upgrading. Keep production repositories and private content outside the acceptance environment.

## What changed

- CLI and MCP no longer approve drafts. Desktop review shows a line diff. Approval expires after 15 minutes and covers one immutable plan. Access to a plan is rechecked against the current source and draft visibility.
- The desktop can apply a draft, display a separate local publication preview and obtain a Reliable Publishing job and receipt without reimporting the article. Use a clean, independent Digital Garden Engine Writing checkout with automatic commit and push disabled.
- Articles have independent UUIDs. Explicit linking handles ambiguous moves. Search supports optional filters and pagination. MDX editing is restricted to one existing description line.
- Garden ownership markers now use YAML comments. The importer still recognizes legacy HTML markers. Older Garden outputs with HTML comments may need review before an MDX build.

## Evidence and limits

The [integration PR](https://github.com/styayur/publishing-workbench/pull/30) exercised Windows WebView2, two-client conflicts and real writer termination after replacement. In a separate approval-driven run a model proposed an article over stdio MCP. After separate human draft and publication decisions, the desktop wrote the exact reviewed revision to a disposable Git repository. [Garden Engine](https://github.com/styayur/rhizomaybor/tree/5eca6bd38eca83bba30a3ebeb957695da92278f9) staged seven published entries, excluded a draft and a private entry, checked 491 links and audited 712 output files. An earlier staging-only check missed an MDX compilation failure. Always verify the full build. No production deployment was exercised.

Run `python tests/native_smoke.py <disposable-engine-checkout>` with Python Playwright, WebView2, Git, Node 22 and both Windows binaries in src-tauri/target/release. Install engine dependencies first. The optional engine test runs a trusted build and replaces only that checkout's generated output. Run builds serially.

The engine gate is an external step. No automatic promotion to production, general media approval, turnkey OS sandbox, complete four-section UI redesign, or automatic reconciliation of older desktop mappings. Protect all plaintext journals. A same-account shell can bypass desktop controls. Live Sanity, native Linux/macOS and code signing remain unverified. The existing CMS adapters retain their destination-specific retry limits. Cargo audit reported maintenance warnings for chrono and unsafe-libyaml.

## Installation and rollback

Verify SHA256SUMS, extract the portable Windows archive and launch publishing-workbench.exe. Keep workbench-agent.exe beside it. WebView2 is required. The files have no Authenticode signature or updater. Before upgrading, close every process and back up application data, the adjacent agent database and all content checkouts together. To roll back restore the matched backup and previous binaries. Never replay an uncertain write just because a local backup was restored.

Source builds require stable Rust, Node 22+, Git and the native Tauri toolchain. Windows requires MSVC. Linux needs the GTK/WebKit development stack. macOS needs Xcode command-line tools. Native packages and signing must be verified separately on their target platforms.
