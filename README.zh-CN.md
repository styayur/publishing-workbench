# Suseng

面向独立作者的轻量、本地优先出版工作台。安排写作与审校，保留多语言版本，在本地构建独立静态站点。

[English](README.md) · [最新正式版](https://github.com/styayur/suseng/releases/latest) · [Editio 说明](docs/release-v0.5.0.md) · [旧版 0.4.2](docs/release-v0.4.2.md)

![日程和中英文版本，Windows 上的 Chromium 运行截图](docs/assets/schedule.png)

## 从日程开始

1. 在日历选择日期，新建作品。正文采用 Markdown。查看每个编辑栏的保存提示。在「作品详情」设置编号、语言、合集、摘要、Slug 和计划。计划日期仅影响日历。
2. 用「＋ 译本」打开并排写作。每个版本独立保存、检索和恢复。用「作品」浏览合集，按 Ctrl+K 搜索正文。
3. 在菜单导入 Markdown、MDX、旧 JSON 或 Suseng 备份。JSON 保留版本 ID。清除浏览器数据会丢失本地内容，请定期备份。没有云同步。
4. Windows 版使用匹配的 SHA256SUMS 校验并解压便携包，安装 WebView2 后运行未签名的 suseng.exe。在站点设置中保存 Git Content 配置，使用独立干净的检出目录，关闭自动提交和推送。按 [Unified Site](docs/UNIFIED_SITE.md) 固定可信引擎。
5. 在「出版审校」核对构建页面、目标与差异，单独确认写入。草稿预览仅供阅读。核对回执和本地文件，手动提交后再处理下一篇。Digital Garden 和 CMS 位于扩展中。[Agent](docs/autogenesis.md) 的草稿审批和出版授权相互独立。

## 从源码运行

升级前请停止应用和 Agent，将两者与内容工作区一起备份。参见 [升级与回滚指南](docs/release-v0.5.0.md)。Windows 以外的平台仍需单独验证。

需要 Node.js 22+、Rust stable、Git。Windows 需要 Microsoft C++ Build Tools 和 WebView2 Runtime；macOS/Linux 按 [Tauri 官方 prerequisites](https://v2.tauri.app/start/prerequisites/) 安装平台依赖。

```sh
git clone https://github.com/styayur/suseng.git
cd suseng
npm ci
npm run tauri -- dev
```

要使用网页版，请运行 `npm run build`，再将 `dist/` 托管在独立的 HTTPS 站点或 localhost。开发服务器不安装离线外壳。凭据、SQLite、Git 和真实出版仅在桌面版可用。

```sh
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
npm test
npm run lint
npm run build
npm run tauri -- build
```

## 架构与目录

[架构图](README.md#architecture) · [源码索引与验证](docs/architecture/README.md)

Content Core 包含 article_id、title、slug、summary、body、cover、authors、tags、metadata，额外保留 format 和 source_path。平台规则都在 extension 中。

## Extension API

Rust `Publisher` trait 保留 `manifest / capabilities / connect / test_connection / transform / preview / create_draft / publish / update / execute`，增加 `target_identity / asset_variant / resolve_asset_source / upload_asset / recover / safe_remote_retry`。`Registry` 注册内置扩展；无需动态插件框架。GUI 只读取 manifest 的 capabilities 和 schema。

统一入口为 `ReliablePublishing::start(extension, action, content, config, asset_base)`；恢复入口为 `retry(job_id, config)`。桌面发布全部经过该入口。旧 `Registry::dispatch` 仅是适配器级兼容 API，不提供日志和幂等保障。

`Prepared` 包含转换内容、HTML、job_id、remote_id、素材回执与 assets_processed。`Receipt` 返回 id / url / status / revision。不支持的操作返回 `unsupported`。Capabilities 为可用能力名称列表，缺席表示 false。

| Extension               | draft | publish | update | delete | assets | 格式与补充能力                         |
| ----------------------- | ----- | ------- | ------ | ------ | ------ | -------------------------------------- |
| WordPress               | ✓     | ✓       | ✓      | —      | ✓      | html, tags                             |
| WeChat Official Account | ✓     | —       | ✓      | —      | ✓      | html                                   |
| Generic REST            | ✓     | ✓       | ✓\*    | —      | —      | html, markdown, tags                   |
| Git Content             | ✓     | ✓       | ✓      | ✓      | ✓      | markdown, mdx, tags, revision, preview |

全部 schedule=false。Generic update 需要配置 update_endpoint，否则明确停止，不重新创建。

## Reliable Publishing

稳定目标 ID 使用扩展 ID + 非密钥目标身份哈希（WP URL/user、微信 AppID、REST endpoint、Git root/profile）。不同目标分别映射。修改密钥不会成为新目标。

```text
running → success
        → failed → retry(same job) → running
        → needs_reconciliation → verify remote receipt → resume
process restart: running → interrupted → resume
safe pre-remote failure → cancelled
```

每个任务持久化六步：transform → upload assets → upload cover → create/update remote → save mapping → complete。SQLite 将 job 和 steps 原子保存。已有 remote_id 时用 update；相同内容/动作/扩展转换版本/非密钥配置/素材哈希跳过远端写入。成功回执先持久化，再保存 mapping。失败、断电和未知远端状态不能被当作不存在的文章。

超时/5xx/回执缺失可能代表服务已创建文章，不能保证所有外部服务恰好执行一次。此时阻止盲目 create，WP 按 slug + job marker 查找回执；Git 通过持久化文件事务恢复；REST 仅在用户确认服务器实现 Idempotency-Key 后自动重发；微信需要人工核对 media_id。所有 REST 任务发送固定 Idempotency-Key 和 X-Article-Id，声明幂等必须由服务器实际兑现。收到无 ID 的 204 创建保留空映射；再次修改时停止，避免重复创建。

素材以 SHA-256 + target_id + variant 保存。WP body/cover 共享素材，微信正文 URL 与永久封面 media_id 分开，Git draft/private/published 隔离。失败后保留已成功素材与快照，恢复不重复上传。未知素材回执先核对。孤立素材在 GUI 报告，不自动危险删除。缓存和任务保存文章/图片，备份时一起保护。

详细状态、schema 与风险见 [docs/reliability.md](docs/reliability.md)。

## WordPress

使用官方 `/wp-json/wp/v2` REST API 和 Application Password。测试 `/users/me`；transform Markdown→HTML；素材 POST `/media` 后替换 URL；按标签名称查询/创建 tags，分类通过 `metadata.categories` 数字 ID 数组映射；第一次 POST `/posts`，已有映射 POST `/posts/{id}`。createDraft/publish 决定 draft/publish 状态，显式 update 保留当前状态。记录 modified_gmt；回执不确定时查找 HTML 中 workbench job marker。避免同时用其他工具修改同篇文章，WordPress 适配器没有使用 If-Match 防止并发覆盖。

## WeChat Official Account

配置 AppID/AppSecret，要求账号具备素材/草稿权限，并配置 API IP 白名单。使用官方 stable_token；正文图片 `media/uploadimg`，封面永久素材 `material/add_material`；替换图片并转换微信兼容 HTML；首次 `draft/add`，映射后 `draft/update` 更新第一个图文。保存 media_id，始终进入草稿箱，publish/delete/schedule unsupported。不提供群发。

## Generic REST

配置 endpoint、POST/PUT/PATCH、Headers、Bearer Token、JSON template，可选 update_endpoint（包含 `{{remote_id}}`）和 update_method。HEAD 用于连接测试。变量支持 article_id、job_id、remote_id、intent、title、slug、summary、body、html、cover、authors、tags、metadata、action；完整字符串变量保留 JSON 类型，内嵌变量转字符串。响应读取 id / url / ETag；update 204 保留原 ID。正文图片必须已有远程 URL，未知 REST 服务没有通用素材上传协议。

```json
{
  "article": "{{article_id}}",
  "title": "{{title}}",
  "body": "{{html}}",
  "tags": "{{tags}}",
  "intent": "{{intent}}"
}
```

## Git Content / Digital Garden Engine

通用 Git 扩展支持 repository_path、profile、content_kind、published posts/projects/library、draft/private/assets paths、auto_commit、auto_push、commit_template。默认均不自动 commit/push。文件写入前保存 before/after 事务快照到 Git 元数据目录；检查 working tree/index，不覆盖未提交用户修改、slug 冲突或有变化的映射文件。提交只包含该任务路径。允许更新工作台上次留下且内容哈希完全一致的未提交文件。事务恢复检查每个文件仍等于 before/after。Git 失败显示步骤与可操作错误；无 reset/force push。Delete 只删除已验证归属的映射文章，素材保留供核对。

| Canonical kind | Published                  | Draft                   | Private                  |
| -------------- | -------------------------- | ----------------------- | ------------------------ |
| Writing        | content/published/posts    | content/drafts/posts    | content/private/posts    |
| Project        | content/published/projects | content/drafts/projects | content/private/projects |
| Library        | content/published/library  | content/drafts/library  | content/private/library  |

DGE profile 使用引擎规定的固定目录，错误配置不会写入 published。Draft 操作优先级最高；metadata.visibility=private 支持私有路径。格式字段控制 .md/.mdx。frontmatter 输出 title/slug/date/status/description/tags，Writing maturity；Project name/year/projectStatus/category/featured/priority/stack/links；Library kind/readingStatus。值可由 metadata 提供，默认值在适配器中定义，未知额外 metadata 不输出。frontmatter 不加入引擎禁止的 article_id；归属 UUID 用正文 HTML comment 保存。素材写到对应 status/assets，链接使用 /garden-assets/内容哈希.ext。

Generic Markdown profile 可配置其他目录，输出 article_id，仍要求 draft/private/published 互不重叠。此 profile 不是任意静态站点生成器的完整 frontmatter 适配。

工作台只写入目标内容仓库。可选的提交和推送可能触发目标仓库的生产流程。[本地集成验证](docs/validation-v0.2.md)未执行生产部署。

## 本地数据与安全

SQLite 位于系统 app-data `dev.styayur.publishing-workbench/workbench.sqlite3`，配套 `.lock`、WAL 和素材缓存。初次启动导入 v0.1 workspace.json，保留原文件；旧历史保留但不会猜测 remote mapping。PRAGMA user_version=1，事务 migration，拒绝未知高版本。`WORKBENCH_DATA_DIR` 可设置隔离的本地数据目录，用于测试/便携配置；凭据仍在系统凭据库，不随数据库迁移。

密钥、AppSecret、Token、Headers 保存在 OS keyring，不写 SQLite/Git，不在错误中输出完整凭据。credential namespace 为 publishing-workbench。配置示例是占位符；本应用不自动读取 .env 中的凭据。网络请求只允许 HTTPS 或 loopback HTTP，不跟随重定向，有限超时/响应大小。私有正文和图片快照在本机磁盘未额外加密；Git profile 不执行 MDX，但站点构建可能执行其中代码，应使用可信内容。

## 限制、贡献与后续工作

Windows x64 便携包依赖 WebView2；没有签名、自动升级或任意外部 API 的恰好一次执行保证。已完成及未完成事项见 [发行记录](https://github.com/styayur/suseng/releases) 和 [可靠性说明](docs/reliability.md)。通过 [Issues](https://github.com/styayur/suseng/issues) 提交脱敏复现，PR 请运行上述检查并说明未验证的集成；不要提交本地数据库、文章快照或凭据。

## 许可证

按 [styayur LICENSE_POLICY](https://github.com/styayur/styayur/blob/main/LICENSE_POLICY.md) 的 Applications 分类，第一方应用源代码（包括内置 publishing adapters 和测试）采用 **AGPL-3.0-only**，见 [LICENSE](LICENSE)。本项目不是独立可复用引擎或协议运行时，因此未把模块人为拆成不同软件许可证。README、docs 和原创示例文字采用 **CC BY 4.0**，见 [LICENSE-CONTENT](LICENSE-CONTENT)。代码示例仍为 AGPL。第三方依赖保留原许可证，见 [THIRD_PARTY.md](THIRD_PARTY.md) 和 [NOTICE](NOTICE)。Digital Garden Engine 仅作为外部兼容目标，不复制或重新许可它的代码。
