# MarkNoria 复用与 Studio 宿主覆盖

本文约束设计与后续接入，不宣称 native 已完成 SDK 集成。

## 已确认的现状

Studio 主线 `7f8241e` 的 Web SDK 固定在 MarkNoria
`cd86d94daf06700522f94a6916bc90c2583c074e`，API 和 bridge 均为 v1。
依据为该提交的 `crates/marknoria/reader-manifest.json` 及
`docs/marknoria-maintenance.md`。GTK 消费方测试使用另一份 M4 固定交付
`667e3ec`，实验补丁仅在临时目录运行。具体版本、兼容性和实测结果见
[GTK 宿主验收](../marknoria-sdk-review.md)。

原版 Studio 使用公共 `marknoria::reader`、`marknoria::web::Service`、`web::reader_assets()` 和 `createReaderClient`。JS 客户端通过 iframe/postMessage 协议工作，**不是 GTK Widget SDK**。当前 native 分支不能仅 import 这个 JS SDK 就得到原生控件。

用户已明确选择：**后续由 MarkNoria 的 GNOME Native 开发线提供 GTK 控件 SDK**。已创建 [MarkNoria #36](https://github.com/messon007/marknoria/issues/36)，详细需求同步在 [gtk-sdk-issue.md](gtk-sdk-issue.md)。当前远端分支名为 `native-desktop`；本轮只读核对了该分支，已存在 `native/linux` 的 reading/source/outline/table/columns/query/jq/annotations、GTK4/libadwaita/SourceView5 依赖和 native/FFI 基础。后续优先审查并抽取这些模块，而不是重新开发同名能力。

“已有独立原生应用”不等于“已交付可嵌入控件 SDK”。需先核对 native 开发线与 Web 公共内核的版本差异，再提供不接管宿主 Application/Window 的 GTK widget、稳定公开命令/事件/状态和固定可消费包。Studio 维护薄宿主适配，不自行复制阅读器，也不以 iframe 偷换纯 GTK 目标。2026-12-19 起按用户要求持续执行，统一验收。已完成[独立 GTK 宿主兼容性检查](../marknoria-sdk-review.md)，正式接入仍待解决版本与长表格问题。

## 复用/覆盖清单

| 范围 | MarkNoria 负责 | Studio 适配与允许覆盖 |
| --- | --- | --- |
| 数据与阅读 | 解析/索引、分页、源位置、搜索、源码/编辑、撤销、保存冲突保护 | 文件授权、项目路径、只读能力、服务生命周期和资源上限 |
| 表格 | 行窗口、列选择、列宽、分页、SQL、图表、选区 | 共用组件/契约；按能力启用，不私改查询语义、页容量或源锚点 |
| 外壳 | 内容区与状态 | 用 Studio 首行标题工具栏、预览/源码/编辑切换及单一页尾替代重复嵌入外壳 |
| 外观 | 公共 presentation 设置、主题、字体、语言、列布局重测 | Studio 设置优先，主题/字号变化保留阅读锚点与编辑缓冲 |
| 批注 | 选区/文档身份/revision/源位置与标记协议 | Studio 批注存储、引用、AI消息、插入/发送；不向 SDK 传入模型凭据 |
| 导航 | 目录、搜索结果、原始行定位、阅读位置 | 主机验证链接/文件请求，保持右侧互斥工作区和返回来源行为 |
| 比较 | 独立产品可有 Compare | Studio 不接入；原有 Git Review/diff 独立保留 |

Web 宿主现有 `settings` 调用使用 `toolbar:'host'`、`notes:'host'`、`selectionMenu:'host'`。模式/保存/搜索/目录和状态通过公共协议交换；不读取子页面私有 DOM、不注入覆盖 CSS、不字符串替换 SDK 源文件。native 同样应沿公共能力契约适配，不把截图当成新协议。

19号稿保留用户之前确认的 CSV/SQL 外壳：框内 Query、Compact、最右图表/复制/换行。当前 SDK 中 `table-query.mjs` 自带对话框、Run query/Reset query 和帮助区域，并非已经提供所有旧外壳的相同布局接口。后续须核对专门的宿主扩展点；缺少时先在上游交付公共 API，不能私改 SDK 后声称“已直接复用”。Markdown 内表格以 `table-controls.mjs` + `table-view.mjs`/`tables.mjs` 为依据，展示分页/列/SQL/图表，不把 CSV 的 Wrap 按钮复制进去。

## 实施验收门槛

1. 固定版本包、许可和锁定依赖随交付提供；在无私有凭据、无 MarkNoria 相邻 checkout/缓存/进程的干净机器独立构建。
2. SDK 能力表逐项列证据；不以同名功能替代源位置、预算、平台与编辑保护验证。GTK 适配的缺口明确列出，不能悄悄回退另一个引擎。
3. 同一真实长文档验证目录/正文/表格锚点、列筛选、跨页定位、草稿/保存冲突、主题切换、批注和宿主授权。
4. UI 检查单一标题/关闭/页尾、菜单焦点、原版图标与排版；Wayland 实测拖动不阻塞聊天、切页不跳焦点。
5. 实施里程碑完成后交给用户验收；本轮只有设计，不将静态检查标为接入成功。

这不扩大主线 `docs/marknoria-maintenance.md` 的同步范围：该计划仍只管理 Web 交付，native 接入研究保持独立分支；不改另一会话的 MarkNoria 工作树。
