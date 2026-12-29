# Suseng v0.5.0 · 验收矩阵

基线为 main 934c73f 和发布标签 v0.4.2 (59eeec0)。施工开始时所有待测项标记 BLOCKED。只凭对应实测记录更新。测试目录中仅允许合成数据。证据相对本目录或指向 CI，本地原始输出保留在隔离的 suseng-evidence 目录。

| ID | 实现 | 方法与证据 | 状态 | 限制 |
|---|---|---|---|---|
| P0.1 | 元数据、图标、仓库 | 比较 repository id、旧链接、发行清单、二进制和配置 / audit.json | BLOCKED | 待更名 |
| P0.2 | src/editio 日程 | 日历单测、跨月和键盘 / web.json | BLOCKED | 无自动发布 |
| P0.3 | 作品、译本、合集与索引 | Vitest、Playwright、SQLite / web.json | BLOCKED | 旧稿缺失字段保留为空 |
| P0.4 | Unified Site、契约和静态夹具 | 构建、链接、隔离、RSS、回滚 / site.log | BLOCKED | 仅合成站 |
| P0.5 | .interface-design、共享样式 | 真实运行截图、深浅与强制色 / web.json | BLOCKED | 待审 |
| P1.1 | 双栏写作、图片、预览与保存 | 实际操作与故障注入 / web.json | BLOCKED | 待测 |
| P1.2 | 修订、冲突、事务和历史 | Rust、并发保存、恢复 / native.log | BLOCKED | 远端状态需核对 |
| P1.3 | Rust 构建、审校、授权 | 合成引擎预览、过期与写后校验 / site.log | BLOCKED | 无生产授权 |
| P1.4 | 多端布局和键盘 | Chromium 7 宽度、缩放、横竖 / web.json | BLOCKED | 非原生移动测试 |
| P1.5 | v0.4.2 便携升级 | 两版 EXE、旧库、回滚、重复启动 / upgrade.log | BLOCKED | 不读取真实密钥 |
| P2.1 | IndexedDB、离线外壳、备份 | 离线重启、导入导出 / web.json | BLOCKED | 自托管 |
| P2.2 | Agent/MCP | 最小来源、草稿提议、独立授权 / mcp.log | BLOCKED | 不接触私人作品 |
| P2.3 | 分块、索引、列表和包体 | tests/benchmark.py / performance.json | BLOCKED | 新能力没有旧版对应值 |
| P2.4 | 故障注入和隐私审计 | Rust、浏览器、构建器、升级 / security.md | BLOCKED | 无生产数据 |
| A | CI 与质量 | fmt、Clippy、Cargo、Vitest、类型、Lint、构建、架构、安全 / checks.log | BLOCKED | 待运行 |
| B | 视觉与交互 | WebView2、Playwright / web.json | BLOCKED | 待运行 |
| C | 出版契约 | 真实构建测试 / site.log | BLOCKED | 待运行 |
| D | Windows x64 | 解压、重启、Git 事务、兼容 / native.log | BLOCKED | 未签名 |
| R1 | PR、main、tag | release_gate.py tag 与 draft、CI 链接 | BLOCKED | 上游门禁 |
| R2 | 正式包 | 下载、清单、校验、release_gate.py publish | BLOCKED | 上游门禁 |
| R3 | Latest 复验 | 匿名下载、解包、复测、发行链接 | BLOCKED | 上游门禁 |
| X | 原生移动、macOS、Linux | 范围核对 | NOT_APPLICABLE | 不发行 |

