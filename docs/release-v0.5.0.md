# Suseng v0.5.0 — Editio

Publishing Workbench is now Suseng. Browse works by local calendar day, pair language editions, compare revisions and review a real static build before a local write. Planning has no scheduler or deployment service.

Publishing Workbench 更名为 Suseng。按本地日期浏览作品，关联和并排编辑译本，比较修订并在写入前审校静态站点构建结果。日程不触发自动发布或部署。

## Windows x64

Download the portable Windows ZIP and SHA256SUMS from the same [release](https://github.com/styayur/suseng/releases). Compare `Get-FileHash .\suseng-v0.5.0-windows-x64.zip` before extraction. Run suseng.exe with WebView2. Windows executables are unsigned. A checksum verifies bytes only. The optional workbench-agent.exe keeps its existing CLI and configuration name.

从同一发行页下载 ZIP 和 SHA256SUMS。解压前用上述命令核对摘要。安装 WebView2 后运行 suseng.exe。Windows 程序未签名，摘要只能检查文件内容。可选的 workbench-agent.exe 沿用原有命令与配置名。

## Upgrade and rollback · 升级和回滚

1. Stop the app and Agent. Back up the complete dev.styayur.publishing-workbench directory with SQLite sidecars, snapshots, Agent configuration, journals and content checkouts including Git transactions. Preserve the old executable and OS keyring. The service remains publishing-workbench.
2. Test a copy first. SQLite user_version remains 1. Additional tables are created transactionally. Existing articles initially appear as individual works. Unspecified language, number and publication dates stay blank. Only associate versions after checking both identities.
3. On failure, stop both clients. Keep the failed copy for inspection. Restore the matching backup together, reconcile external writes and reopen with the original build. Old clients cannot display new revision tables. Export new work before restoring. Never blindly replay a remote job.

先停止应用及 Agent，备份上述完整目录、SQLite 旁文件、快照、内容仓库和事务数据。保留原程序和系统凭据。在副本上升级，数据库版本号仍为 1，新增表通过事务创建。旧文稿按单版本作品展示，缺失字段保留为空。核对身份后再手动关联。回滚时停机保留故障副本，导出新增作品，成套还原并核对外部写入，再用旧程序打开。旧程序不能显示新修订表。不要盲目重放远程任务。

## Web/PWA

Extract the Web ZIP to a dedicated static origin with HTTPS or localhost. Wait for the first complete online load before working offline. Export portable JSON snapshots from the menu. They include private text. Protect them. History, credentials, transaction logs, image bytes and machine-local bindings stay on the device. Transfer snapshots explicitly. A matching reimport is skipped. Divergent versions become separate drafts.

将 Web ZIP 解压到独立静态站点，通过 HTTPS 或 localhost 访问。首次联网加载完成后方可离线。菜单可导出当前各版本的 JSON 快照，其中包含私有正文，请妥善保管。快照不含历史、凭据、事务、图片文件或本机绑定。浏览器不能出版。通过文件显式迁移。重复导入相同版本时跳过，存在差异时另存草稿。

## Scope and limits · 范围与限制

The Site review path accepts plain Markdown Writing with a single destination, explicit first publication date and no media. Use the advanced editor and the existing guarded adapter for other kinds, path imports and assets. [Site setup](UNIFIED_SITE.md) and [recovery](reliability.md) remain applicable. A successful preview does not deploy a site. Windows and the Web client are the release targets. No native phone, macOS or Linux package is supplied.

站点审校入口限纯 Markdown Writing、单一目标、明确的首次出版日期与无媒体稿件。其他类型、文件路径导入和素材使用高级编辑器与原有受保护的适配器。预览成功不代表站点上线。本次覆盖 Windows 与 Web，不发行原生手机、macOS 或 Linux 安装包。
