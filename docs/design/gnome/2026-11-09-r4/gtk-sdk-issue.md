## 目标与分支边界

为 Codex Thread Studio 的 GTK4/libadwaita 原生版本提供**可嵌入、可复用的 MarkNoria GTK 阅读器控件 SDK**。由 MarkNoria 维护通用阅读/编辑/表格控件，Studio 只维护聊天、工作区和宿主授权适配，避免 Studio 复制一套阅读器。

用户明确要求：这项能力后续在 **GNOME Native 开发线**推进。当前远端对应分支是 `native-desktop`，已有 `native/linux` 和 `gnome` feature；请基于该开发线拆分工作，不直接将 GTK/FFI 依赖合入 Web 主线或现有 Web SDK 交付。本 issue 是需求与里程碑记录，尚不表示原生集成已经可用或已经通过用户验收。

## 已核对的基础与缺口

- `native-desktop` 已有 GTK4/libadwaita/SourceView5 依赖，以及 `native/linux/src/{reading,source,outline,table,columns,query,jq,annotations}.rs` 和 `src/native` / `ffi`。优先审查并抽取这些经过验证的实现，不能从零重复开发同名功能。
- 当前 Studio Web 消费的固定公共包 `64765f26d9c56d16b7970e632cde0b56d34e66fd` 有 toolkit-free Rust reader 与 Web/iframe SDK，并不交付 GTK Widget。不能把现有独立 GNOME 可执行程序或 JS host-client 当成可嵌入 GTK SDK。
- 原生开发线与 Web 固定交付版本存在演进差异。第一阶段须列出差异/可复用模块/未验证能力；旧模块存在、旧测试通过或 Web issue 已关闭，都不能直接证明 GTK 功能等价。

## 公共控件与宿主接口

提供独立可消费的 Rust crate/feature（命名由维护者决定），可将 reader widget 放入宿主自己的 `GtkBox`/`GtkPaned`，不要求接管 `GtkApplication`、创建主窗口或使用 MarkNoria 独立应用导航。

要求提供版本化、文档化的公共命令/状态/事件：

- 打开授权文档、取消加载、关闭/销毁；以 document identity + revision 隔离迟到结果。
- Preview / Source / Edit 模式、目录、搜索（区分大小写、结果计数/分页、前后匹配）、原始行定位和阅读位置恢复。
- dirty/busy/error/capabilities、保存与保存冲突、选区及源位置、表格位置、链接/资源打开请求、批注请求及持久标记。
- 异步任务可取消；解析、索引、搜索、查询、转换/缓存由共享 Rust 内核完成，不在 GTK 主线程执行重计算。GTK 主线程只处理控件/布局/输入；限制并发、缓存、结果大小和生命周期。
- 使用当前公共 Rust reader/core/runtime 的能力；缺少接口先在所属公共层补齐。不要让下游依赖私有 GTK 子控件树、内部 CSS 类、实现文件路径或复制源码。

## 宿主可覆盖项

1. **嵌入模式可隐藏内置身份区/标题栏/工具栏/页尾**，由 Studio 提供唯一一套；同时允许 standalone 使用同一组件与默认控件。文档标题、模式、保存等状态可被外部控件双向驱动。
2. Studio reader 标题栏所有工具必须在**首行**，顺序与原版保持一致。长文件名/路径先省略；窄宽度使用明确的紧凑/溢出机制，不能把工具换到第二行。不能出现两个永久关闭按钮或重复页尾。
3. 主题、界面/正文/代码字体和字号、语言、阅读设置通过公共 API 设置；深浅色和字体变化保留锚点、表格页、选区及未保存编辑。
4. 宿主接管文件选择、项目/共享路径授权、读写能力、链接导航、批注存储与菜单动作。SDK 负责通用选区/原文锚点/标记，Studio 附加 AI 引用、插入和发送，不将模型凭据交给 SDK。
5. 提供工具栏/action slots 或等价公共扩展：支持 Studio 已有 CSV/SQL 的 Query、Compact、最右侧 Chart/Copy/Wrap 排列。内部的分页/查询/表格布局仍由共享 SDK 维护，不靠私改 CSS 或查找控件实现覆盖。

## 功能与行为范围

- Markdown 普通和大文件的 Preview / Source / Edit 并列可切换；保留源码高亮、目录、搜索、源行映射。所有行号/偏移/Unicode 单位和 revision 语义须明确，不能用渲染后的段落序号冒充原行号。
- 分页编辑、页内撤销/重做、保存到原文件及外部修改冲突保护。模式切换不自动保存，内存中保留修改；保存或切页才写文件，保存失败不翻页。暂不要求跨页大范围编辑或磁盘草稿功能。
- Markdown 表格菜单与 MarkNoria 共用行为：行范围、上一页、页码/总页数、下一页、列选择、按能力启用 SQL/Chart。列菜单含查找列、全选、清空、编号、选择计数、Apply（至少一列）、Reset widths；勾选草稿在 Apply 后生效。不要另造底部第二套分页。
- 大表格按需分页/投影；列宽可调整，自动换行和行高随实际可见列更新。翻页、列筛选、跳源行、拖动宿主分隔线不丢锚点、不无故跳焦点，不以全量控件重建换取表面功能。
- 保留表格单元格选择/完整内容查看、只读 SQL（ORDER BY/WHERE 等现有 SQLite 语义）、图表和查询来源映射；不静默只查询当前页。
- 完整 Markdown 内容包括代码、图片、数学公式、Mermaid、PlantUML、D2。复用现有可隔离的图表引擎，保留内容净化、资源预算与离线资源交付；不将整个 reader 偷换成 WebView。确有引擎进程依赖时明确记录可安装交付与限制。
- 对 CSV/TSV/XLSX、JSON/JSONL/YAML/XML、PDF、EPUB/HTML、图像等现有通用阅读能力列出 GTK 能力矩阵和分阶段缺口，不能因有同名入口就标为完成。可独立建子任务。
- **Studio 明确不需要独立双文档 Compare**；不以此为前置、不恢复 #35 的需求。Studio Git Review/diff 不在本 issue 内。

## 交付与回归验收

- 固定提交/版本、manifest/hash、API 兼容说明、许可/第三方清单、文档及最小 GTK 嵌入示例；下游无需私有仓库凭据、相邻 checkout、开发者缓存或预启动 MarkNoria 程序即可独立构建运行。
- GTK 是独立/可选交付，不能使现有 Web/Windows/macOS 构建和公共 CI 被迫安装 GTK。记录 Ubuntu 26.04 的 GTK4/libadwaita/SourceView 系统依赖。
- **Ubuntu 26.04 GNOME + Wayland** 是验收环境；不以 X11 smoke test 替代。验证键盘/IME、焦点/Tab/Esc、可访问名称、深浅色、大字号、分隔线拖动和连续开关文档。
- 用真实大文档和大表格评测，不能只用小文件：已有用户场景约 4.1MB、26MB/30MB Markdown，覆盖巨大单表、很多表、长列名、超长单元格和图表。真实项目文件不得未经授权发布；提交经许可或去敏 fixtures 及可复现大样本生成方式。
- 报告机器/窗口/样本哈希，分别测冷/热打开、目录可用/首屏可读、章节跳转、分页/列筛选、拖动响应、主线程最长阻塞、峰值/稳态内存和关闭后资源回收。首次基线评审确定可复现的量化预算，不能仅用“不卡”或平均值宣布通过。
- 同一 fixture 比较 Web 与 GTK 的内容完整性、源映射、搜索计数、表格/编辑/查询结果及保存冲突；设计相似不等于行为一致。

## 里程碑（每个重大阶段停止，交给用户审核）

- [ ] M0：现有 native 分支代码/共享内核审计、公共 API 提案、能力差异矩阵与测量基线；先交设计与最小嵌入方案。
- [ ] M1：可独立消费的 GTK widget + 最小宿主示例；Preview/Source、目录/搜索/行定位、宿主首行工具栏与主题；真实大文件验证。
- [ ] M2：表格分页/列菜单/列宽/SQL/图表/完整 Markdown 图表；拖动、焦点、选区、锚点与资源预算回归。
- [ ] M3：分页 Edit/保存/冲突、批注和 Studio 宿主扩展；剩余格式能力以明确子任务/证据逐项交付。
- [ ] M4：固定包、干净机器独立构建与 Studio GNOME 分支集成验收。Web 主线不因此自动采用 native 依赖。

相关：#2/#4/#5/#6/#7 是已有 Web 复用与交付基础；此 issue 单独管理 native GTK 控件，不能改写这些 Web 任务的范围。每阶段需提供可运行示例、截图、指标和已知限制，等待用户审核再继续。
