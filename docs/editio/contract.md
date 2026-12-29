# Site Publishing Contract v1 · 站点出版契约

[Reference configuration](../../tests/fixture/contract.json) · [Manifest v1](../../tests/fixture/site.manifest.json) · [Builder](../../tests/fixture/scripts/build-static.mjs)

The desktop keeps the public Unified Site v1 boundaries. The separate trusted engine owns the contract. The app only invokes the pinned entry with isolated source and output paths. A content checkout cannot replace the engine, choose a command or authorize its own output. The example is a configurable Writing profile. Edit its rules in the engine and review a new pinned commit before use. Unknown versions, conflicting directories, unsupported routes or unsafe file types fail closed.

桌面端保留 Unified Site v1 边界，独立引擎持有契约。内容仓库不能选择可执行命令。引擎规则修改后应重新审核和固定提交。未知版本、目录重叠、不支持的路由和文件类型会阻止构建。

| Property                               | Meaning / 说明                                                                                                                          |
| -------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| version, contentRoot, directories      | Version and distinct published, drafts and private partitions / 版本与三个互斥目录                                                      |
| extensions, frontMatter, slug          | Allowlisted plain Markdown, required fields and lowercase kebab slug for this profile / 文件类型、必填字段及链接规则                    |
| languages, numberPrefixes, collections | Configure language tags, allowed identifier prefixes and collection routes / 自定义语言、编号前缀和合集路由。示例中的编号不是应用默认值 |
| assets                                 | Published assets stay in their own partition. The text-only builder rejects embedded media / 发布资源单独隔离，纯文本审校不接受内嵌媒体 |
| builder                                | Entry, source/output arguments, three required build checks / 固定入口、参数与构建、链接、产物三项校验                                  |
| routes                                 | Per-edition slug, HTML preview and RSS / 独立永久链接、预览页面与 RSS                                                                   |

First publication date alone determines recency. Editorial order sorts collection entries. The example leaves legacy unnumbered essays unnumbered. The legacy six-kind test also exercises MDX via the original adapter. The synthetic builder handles Markdown Writing only and does not evaluate user code.

最近作品只按首次出版日期排序，合集按编排顺序排列。旧稿可缺省编号。六类文稿通过原有适配器分别验证，合成引擎仅构建 Markdown Writing，禁止执行稿件代码。
