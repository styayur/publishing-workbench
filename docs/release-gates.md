# Stable release gates

Use an authenticated maintainer account on a clean checkout. Never move a tag or
replace historical assets. Keep time-stamped evidence from each step.

1. Complete local and isolated acceptance. Merge through a PR after required checks.
2. Fast-forward to the merge. Wait for main CI. Run `python scripts/release_gate.py tag`.
   Only on success create a new version tag at HEAD and push that one ref.
3. Wait for the tag push CI. Run `python scripts/release_gate.py draft`. Only on success
   create the draft targeting the full commit. Download all three CI archives from the tag
   run, check GitHub digests and use those binaries and notices unchanged.
4. Package git archive at the tag and both the Windows and Web ZIPs. For Editio run
   "python scripts/package_editio.py NEW_DIRECTORY" from the clean tagged checkout. Include provenance, license
   files and SHA256SUMS. Upload without clobber. Authenticated download of every
   draft asset must match the staged files. Inspect ZIP contents, source commit,
   application version and run the extracted desktop and MCP tests.
5. Run `python scripts/release_gate.py publish --assets PATH` against the authenticated
   download. After all checks pass, publish as Latest. Repeat anonymous downloads,
   checksums, archive tests and native launch. Report any failure without rewriting history.

The helper checks live refs, run chronology and digests. It does not enforce GitHub
permissions or replace human release control. Artifact attestations would add a
workflow identity to the digest. They need trusted OIDC and attestation write access.
This patch keeps read-only CI permissions. Windows binaries remain unsigned.
