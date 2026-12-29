# Editio 安全与故障记录

所有内容测试仅使用合成稿件、临时工作区与本地 Git 库。站点引擎为单独的无远端固定提交。在复验旧版本前从 v0.4.2 正式版核对实际 ZIP 的 SHA-256。旧包摘要为 3216d19d36803a974bd7e232225b7f5df4ebd0fc873185d7217e902f0dcd7eba。

| 边界                         | 验证与处理                                                                                                                                                                                                           |
| ---------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 写入路径、符号链接与重解析点 | Git 适配器按组件验证仓库内路径。增加 Windows 重解析点与失效链接拒绝。既有草稿跨 published 边界、异常目录和未授权目标测试继续运行。                                                                                   |
| 并发、恢复、迁移             | 比较版本号后用 SQLite 即时事务或 IndexedDB 严格事务保存。中断快照与修订隔离。强制中断、双窗口冲突、外部文件变更与缺失索引见 editio_web.py、editio_faults.py 和 storage/editio.rs。重新打开旧库检查配置、任务和映射。 |
| 构建器和 Git                 | 引擎提交、运行时、已安装文件与输入摘要绑定短期授权。构建子进程环境受限。参数数组传入 Git。测试没有自动提交、推送或部署。超时、错误链接、已有文章、重试和临时目录清理使用真实子进程与临时仓库。                       |
| Markdown、MDX、XSS           | 阅读使用 DOMPurify 白名单和无脚本沙箱。真实站点结果经 Rust 和前端双重清理。构建器只信任操作者固定的代码。Agent 提案排除 JSX 与模块代码。保留老版的人工 MDX 流程，源站点仍需自己审查可执行内容。                      |
| 私有内容、日志与密钥         | 发布夹具只遍历允许的已出版目录，校验整个输出、内部链接、私有标记和 RSS。凭据留在原 OS Keyring。旧版恢复和 Agent 测试均用隔离配置。测试未读取真实凭据。只保存脱敏测试摘要。                                           |
| PWA 与备份                   | 缓存键包含应用 scope 和构建内容摘要，只预缓存构建文件，不缓存草稿或携带 Authorization 的请求。浏览器不注册出版 IPC。导出会去除路径绑定和内部授权标志，正文和用户的自定义元数据仍须自行保密。                         |
| Agent 权限                   | 仅扫描授权目录。排除 private 目录和私有元数据，译本诊断限制在同一来源。提议日程只影响待审稿。MCP 测试拒绝自行批准和未获批执行。                                                                                      |

## 重现

使用 README 的构建步骤，安装 Python Playwright 和 Chromium。在隔离 Windows 测试目录中运行 `python tests/editio_site.py engine.txt`。将输出的独立引擎路径设置为 WORKBENCH_UNIFIED_ENGINE、WORKBENCH_SITE_E2E_ROOT，将该副本的完整 HEAD 设置为 WORKBENCH_UNIFIED_REVISION。WORKBENCH_GARDEN_NODE 为本机 Node 可执行文件的绝对路径。WORKBENCH_TEST_BIN 为解压出的 Windows 程序目录。保留所有测试副本用于审核。

- `python tests/editio_web.py dist evidence` 与 `python tests/editio_scale.py dist scale.json`
- `python tests/editio_native.py WINDOWS_BIN evidence` 与 `python tests/unified_native.py`
- `python tests/portable_upgrade.py OLD_BIN WINDOWS_BIN` 与 `python tests/editio_faults.py OLD_BIN WINDOWS_BIN`
- `cargo test --manifest-path src-tauri/Cargo.toml --test reliable unified_site_checkout -- --ignored`
- `python tests/mcp_smoke.py WINDOWS_BIN/workbench-agent.exe`

桌面稿件、日志、IndexedDB 和备份没有额外加密。Windows 本地 GNU 构建需要匹配的 WebView2Loader.dll，发行包必须复验标签 CI 的 MSVC 产物。移动截图来自浏览器标准视口。

## 合并前复核

并排编辑时，未落盘的修改会阻止切换到扩展。构建审校进行中也会阻止切换工作区。旧稿导入时私有标记优先。构建夹具拒绝与 published 冲突的 visibility、private 和 draft。重复导入同一个冲突快照时使用稳定副本 ID，副本有新编辑时停止覆盖。Playwright 在两次导入之间重载并检查结果。

Windows CI 在独立构建后运行 python scripts/check_editio.py dist。脚本分别核对原始浏览器样本、分块和实际离线资源。与旧标签复测相比，本地全部资源 gzip 从 140134 增至 166534 字节，增加 26400 字节。首页 JS 压缩后约 78.6 kB。新增图标、离线外壳、日程、版本保存和审校增加总量，编辑、阅读和高级界面按需加载。十万字输入中位数从 50.05 增至 66.65 毫秒，包含工作副本暂存和两帧绘制。保留早期打开超时样本和优化前后的全部分组。独立机器执行的 CI 检查不会替代浏览器实测或人工批准。
