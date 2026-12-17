# v0.4.2 — Atelier Final

## Windows x64

These instructions apply to 0.4.2 builds. Check [Releases](https://github.com/styayur/publishing-workbench/releases) for availability. Use the portable ZIP and SHA256SUMS from the same version.
Compare `Get-FileHash .\publishing-workbench-v0.4.2-windows-x64.zip` with the matching line before extraction.
Run publishing-workbench.exe with WebView2 installed. Unsigned. A digest checks bytes, not publisher identity.

以下说明适用于 0.4.2 构建，请先确认该版本已发布。从同一正式版本下载便携包和 SHA256SUMS，先核对上述命令的结果，再解压启动。程序未签名。
在 Extensions 选择 Git Content，指定独立干净的目标库，关闭自动提交和推送。
按 [Unified Site](UNIFIED_SITE.md) 或 [Digital Garden Engine](confluence.md) 配置可信构建器。
在 Editor 的文章属性中用本地路径导入，检查正文和元数据。只有核对过路径与版本才勾选绑定。
保存本地，检查 Preview，再在 Publish 选择目标和操作。核对 Git 差异，手动提交后再处理下一篇。
按 [Agent 配置](autogenesis.md) 授权最小来源。先审草稿差异，再核对构建页，最后单独授权写入。
Agent 仅支持纯 Markdown Writing 直接出版。遇到冲突先核对文件和任务历史，旧授权失效后创建新提案。

In Extensions configure Git Content on a clean checkout with both automatic Git actions off.
Follow the linked engine guide. Import through Editor properties. Bind only a verified source.
Review Preview and Publish, inspect the local diff and commit before the next job.
Use the Agent guide above to limit sources. Approve the draft separately from its built page.
Only plain Markdown Writing is supported for Agent publication. Deployment belongs to the site.

升级前退出桌面端及 Agent，备份应用数据目录、SQLite 及其旁文件、Agent 配置与日志、内容库及 Git 事务目录。
保留原程序与系统凭据。恢复时停机还原整套备份，先核对外部写入，避免重复提交。
Close all clients. Back up the full data folder, SQLite sidecars, Agent configuration and journals,
content and Git transactions together. Keep the old binaries and OS credentials. Restore the matching
set while stopped and reconcile external writes. No schema migration. See [recovery](reliability.md).

## Maintenance scope

This patch checks static engine and installed file bytes across approval, narrows child environment
access, protects scratch directories and stops retries from replaying written transactions over rollbacks.
See [release procedure](release-gates.md). Future scope only includes multilingual and additional Agent
content types, graphs, more adapters, cloud accounts and sync, unattended publication, deployment,
other platforms, major migrations and UI redesign. None are enabled here.
