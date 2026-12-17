# Publishing Workbench v0.3.2 — Confluence

Windows x64 portable build. Unsigned. No production deployment client.

## Digital Garden publication

The desktop now builds a candidate site before offering authorization for a reviewed Markdown plan. Staging alone cannot issue a confirmation. The engine must validate content, build the static site, check internal links, audit the export and produce a nonempty article page. The five-minute confirmation window begins after the build. The journal records the input and rendered page hashes with the plan. Desktop Git operations that change public content under the Digital Garden Engine profile also pass through the gate before transaction writes.

**Setup change for Garden users.** Use [the operator guide](confluence.md) to configure an independent disposable engine checkout and an absolute Node executable. Missing prerequisites block publication. Other profiles keep their own validation contracts. Only use trusted build hosts, trusted existing site content and restricted OS identities. No arbitrary shell commands are accepted through the agent protocol.

## Verification and compatibility

- [v0.3.1](https://github.com/styayur/publishing-workbench/releases/tag/v0.3.1) remains available. Close all processes and back up the matching workspaces, databases, sidecars and checkouts before changing versions. The desktop schema and the existing agent configuration are unchanged.
- For Windows acceptance run the full native test with the engine path. It exercises broken links after successful staging, changed inputs, stale confirmations, receipt lookup, interrupted writes and concurrent clients. Automated fixture approvals never authorize publication of a real article.
- Windows CI validates revocation and restricted-account reads in an isolated test directory. Configure equivalent protections for your own deployment. A process with the operator's own shell access can still read unencrypted journals and control the desktop.

## Boundaries

No Authenticode signature, independent macOS/Linux distribution, automatic updates or live hosted CMS guarantee. The reviewed path is limited to Markdown Writing posts without detected images or executable MDX. Existing Garden code and dependencies are trusted. The engine checkout's generated directories are replaced during builds. Generic Markdown and Unified Site are separate profiles. No private site sources are included in the release.
