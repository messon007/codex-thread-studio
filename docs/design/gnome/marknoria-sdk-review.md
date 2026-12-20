# MarkNoria GTK SDK 消费方验收

## 2026-12-21 阅读中切换语言与暗色目录

完整应用的可选 `reader-sdk-check` 构建曾在切换语言后只更新宿主标题栏和页脚。
现在通过 `ReaderWidget::set_ui_messages` 同步表格工具栏、列选择器和目录。
切回英文时恢复默认消息。文档内容和列名保留原文。暗色下，目录卡片的半透明
背景曾使正文标题穿过搜索框。宿主在此阅读器内为带背景的卡片使用不透明的
窗口主题色。截图检查对照打开目录前后的实际标题像素，两组旧截图均能复现。

沿用下文固定归档和网关。请为每次测试指定新的私有输出目录。

```sh
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --desktop "$PRIVATE_DARK" --zh-dark
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --desktop "$PRIVATE_EXPERIMENT" --zh-dark --experiment "$PATCH" --document "$REPORT"
```

在 Ubuntu 26.04.1 的独立 GNOME Wayland 显示器上，从英文切换到中文，
打开列菜单与目录，切换源码和预览，再切回英文。只读副本、第 5 行位置
和聊天草稿都保留。检查按表格分组，避免误读聊天区同名按钮。列菜单截图
包含独立弹窗，只在测试专用虚拟屏幕内采集。

| 构建 | 结果 |
| --- | --- |
| 原始归档，暗色 | 30 项导航通过。总体验收失败。英文 Chart 按钮右边界超出 14 像素，Copy 和 Wrap 的左边界已超出窗口。 |
| 临时补丁，暗色 | 32 项通过。中英文各 8 个操作均在窗口内。打开并关闭 15,393,870 字节的报告副本，原件 SHA-256 不变。 |
| 同一组程序，英文浅色 | 23 项通过，未测到工具栏越界。 |

另用临时补丁复测独立中文暗色宿主，420、500、700、920 像素四档都显示
全部 8 个操作，搜索和模式菜单通过。完整应用的检查使用 1600 × 1000 虚拟屏幕。

证据保存在本机 `/media/rui/studio-native-quality-build/tmp/r43-sdk-language-dec21/`。
对应目录为 `plainfinal`、`verified`、`lightfinal`。检查 `table-bounds.json`、
`columns-zh.png` 和 `outline-zh.png`。未验证所有 SDK 对话框的翻译。
临时补丁未进入默认包。默认阅读器的中文高对比度目录另见 `default-outline`。

## 2026-12-21 只读快照内的链接跳转

在完整应用的可选 GTK SDK 构建中，点击段落中的 `#L12` 曾经显示正确行号，
却释放了只读副本，工具栏出现 Edit。带路径的同文件链接也会重新读取磁盘。
现在同文件跳转复用当前控件和授权。跨文件跳转沿用宿主授权和历史记录。
标题通过 SDK 工作进程已有的目录分页查找。每次请求对应一个编号，
宿主只保留目标标题及其重名次数。关闭控件后迟到的结果不会操作新文档。

使用下节两条命令重新构建。测试在独立的 Ubuntu 26.04.1 GNOME Wayland
虚拟屏幕运行。GTK 为同一段的多个链接报告相同的辅助功能边界，部分字符
尺寸为零。测试在浅色 Yaru 橙色强调色下识别实际绘制的链接下划线，
向段中的不同链接发送指针点击。这个识别步骤只用于固定环境的测试。

- `#L12` 和 `review.md#L5` 均保留原快照、只读状态和关闭操作。
- 打开后将模拟文件替换成一行。点击 `#next-steps-1` 仍跳到原文第 20 行。
  缺失标题显示提示，行号和快照未变。测试随后恢复模拟文件。
- `notes.md#details-1` 的第二个同名标题位于下一批目录的第 547 行。
  跳转后只有一个返回操作，返回第 5 行，输入框草稿保留。
- 原始归档通过 23 项导航检查。窗口宽 1600 像素，复制和换行按钮的左边界
  已到 1620、1660 像素，整体检查失败。现在 `table-bounds.json` 记录按钮
  在窗口中的位置，即使没有英文 GTK 警告也能发现越界。
- 临时补丁组通过 25 项检查，含 15,393,870 字节报告副本的打开和关闭。
  原件 SHA-256 未变。两按钮的左边界分别为 1389 和 1429 像素。补丁只应用于临时解包目录，未纳入默认安装包。

本机证据在 `/media/rui/studio-native-quality-build/tmp/r43-sdk-navigation-dec21/`。
`painted` 为修复前复现，`plain` 为原始归档，`verified-retry` 为临时补丁对照。首次补丁组在应用启动前被终止，复测前核对了三个可执行文件的 SHA-256。
该轮完整桌面采用浅色主题。仍需上游交付兼容的 GTK 绑定、长行处理和窄栏工具栏，
才能在普通版本采用该控件。

## 2026-12-21 在完整 Studio 应用中验证 GTK 阅读器

提交 `12b8e11` 在 Ubuntu 26.04.1 通过独立 GNOME Shell 和 Wayland 虚拟显示器，启动
Studio 原生应用、托管网关和匹配的 MarkNoria 工作进程。验证版使用
`reader-sdk-check` 和固定归档 `667e3ec`。沿用独立的 GTK 绑定清单。
普通构建不需要私有 SDK、相邻工作树或额外凭据。

在新目录中运行以下检查。网关需要启用同名功能。原始包在该宽度预期返回非零。测试依赖与原生导航
检查一致，并需要 Pillow 读取窗口截图。

```sh
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --desktop "$PRIVATE_PLAIN"
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --desktop "$PRIVATE_PATCHED" --experiment "$PATCH" --document "$REPORT"
```

每次运行在 `inputs.json` 记录归档、补丁及三个可执行文件的 SHA-256。
私有工作目录中有 `navigation.json`、`desktop-preview.png` 和
`source-restored.png`。截图仅含生成样本。测试用独立的模拟提供方，
通过指针点击两个链接，使用 AT-SPI 切换视图和会话，另通过私有总线
触发桌面文件打开事件。没有提交模型请求。

| 验证场景 | 结果 |
| --- | --- |
| 从聊天打开 `review.md#L5` | 右侧显示预览，第 5 行定位正确，聊天保持居中 |
| 从源码切换会话再回来 | 恢复第 5 行、源码模式和输入框草稿 |
| 从正文进入另一份文件并返回 | 使用同一位置的返回操作，原文保持第 5 行 |
| 替换、关闭或直接退出 | 只读副本权限为 0400，内容与输入逐字节一致，正常退出后无残留 |
| 受保护的网关连接被替换 | 单元测试确认丢弃未完成请求，断连时不读取旧会话内容 |

完整应用采用 1600 × 1000 逻辑像素和浅色主题。原始包的 17 项导航检查
全部通过，但预览截图中复制和换行已越过窗口边缘。GTK 报告表格工具栏
至少需要 669 像素，可用宽度只有 546 像素。采用临时补丁后，工具栏分为
两行。该组另外打开 15,393,870 字节的 `tests.review.md` 副本，通过 19 项
检查。原文件校验值未改变。此次完整桌面测试验证了大文档的打开和关闭，以及小文档之间的切换，
逐格内容对照仍见下节。

两次运行后新增了 `result.json`。用两份原始日志重放汇总步骤，导航通过但
GTK 报告表格宽度不足时，整体结果为失败。当时依赖 GTK 的英文诊断。
后续版本增加了按钮边界检查。机器本地记录在
`/media/rui/studio-native-quality-build/tmp/r43-desktop-mount-dec21/`
下的 `plain` 和 `official` 目录，后者使用补丁。

初次截图中，整个阅读器被加入标题栏高度组，拉高了会话和聊天区域。
现在只把各自的首行加入该组。辅助功能接口为不同容器返回的垂直坐标
基准有差异，最终检查比较截图中的实际图标，并人工查看整窗。首次
直接关闭窗口留下临时副本，现已在所有关闭确认通过后主动释放。
早期测试未最大化窗口，内联链接的字符边界也不可靠。最初的回归样本只点击段首链接。
上文的只读快照章节记录了后续的段中链接验证。

同一提交还复测了独立控件程序的中文暗色模式。固定补丁下，420、500、
700 和 920 像素四档均显示全部八个表格操作，检查截图未见越界。
搜索、紧凑模式切换、传输与建索引时取消和替换均通过。该轮完整桌面
只测了浅色模式，不能将独立控件截图视为完整暗色界面的验收。

SDK 仅接收经网关验证的只读副本。标题片段、已有批注和恢复编辑页等
需要原文映射的情况仍交给 Studio 阅读器。此验证不覆盖 SDK 原文件
写入、AI 批注、全高目录布局、异常断电清理或真实输入设备。
默认安装包继续保留 Studio 原生编辑能力。下节所列原始包窄窗问题仍在。

## 2026-12-21 共用阅读区与窄窗验收

[上游 #36](https://github.com/messon007/marknoria/issues/36) 已关闭。通过 gh
核对的 native-desktop 分支为 `15db75c`。本节实测对象仍是固定归档
`667e3ec`，沿用下文的独立 GTK 绑定清单。当前不替换默认阅读器。

Studio 在 `028b643` 中抽出原生标题栏、查找栏、页脚和本地化行号。
兼容性程序将 ReaderWidget 装在这套控件中，只使用 ReaderChrome 的目录，
不重复挂载 SDK 标题栏或页尾。授权对象是只读副本，因此隐藏选择文件、
编辑和保存等操作。中文暗色测试覆盖宿主和表格工具栏的部分文案。

从源码返回单元格时，控件可能直接完成定位，未发出新的忙碌状态。
宿主现在核对请求编号并读取实时模式。测试通过可见菜单来回切换，
同时检查正文、按钮激活和可用状态。另测了尾随空格、前后匹配、
关闭搜索、目录、源码翻页和关闭文档。中文按钮在 420 像素仍可并排，
测试进一步缩窄触发折叠菜单。

| 右栏宽度（逻辑像素） | 原始 M4 英文浅色，越界操作数 | 临时补丁英文浅色及中文暗色，越界操作数 |
| ---: | ---: | ---: |
| 920 | 0 | 0 |
| 700 | 0 | 0 |
| 500 | 3 | 0 |
| 420 | 5 | 0 |

原始 M4 在 500 像素时图表、复制和换行超出右栏，420 像素时还包括 SQL
和全宽。使用生成样本时，截图检查要求前后翻页、列、SQL、全宽、图表、
复制、换行八种操作全部可见且未越界。失败时保留四张截图，进程返回非零。
以下首条命令在原始包上预期失败，第二条只在临时解包目录应用固定补丁。

```sh
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --line 5 --verify-table-line 5 --snapshots "$PRIVATE_BASE"
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --line 5 --verify-table-line 5 --snapshots "$PRIVATE_PATCHED" --experiment "$PATCH" --zh-dark --interrupt --interrupt-index
```

Ubuntu 26.04.1 独立 Wayland 会话中，补丁组通过传输取消、替换及索引中
取消、关闭和替换。另用补丁组验证 15,393,870 字节评审稿副本的第 1810–1815 行，
以及 33,574,894 字节 CRLF 文件的第 9、9909、19816 行，逐格一致。
两份文档均通过源码前后翻页并返回原始字节位置。常规安装包不包含兼容性程序、
临时补丁或私有 SDK。切换默认实现前仍需兼容的固定交付、原版长行及窄窗
复测，以及原文件编辑、批注和资源访问的宿主授权验证。

## 2026-12-20 只读传输免去网关预索引

验证对象为单独编译的 Linux 托管网关和 GTK 兼容性程序。普通安装包继续使用
Studio 的原生阅读器。重新核对 [#36](https://github.com/messon007/marknoria/issues/36)
和开发分支后，仍使用固定交付 `667e3ec`，沿用下文的独立清单对齐 GTK 绑定。

之前先在网关建立完整文档索引，再逐窗请求源码，控件收到副本后还会建索引。
现在通过受保护的 `POST /studio/native/markdown/export` 单次请求传输源码。仅在 Linux
启用 `reader-sdk-check` 并以托管模式启动时注册此路径。普通托管构建、Web
桌面和远程服务器均未注册。验证程序将 `READER_CACHE_DIR` 指向普通文件，
使网关不能在此建立文档索引。控件使用自己的独立索引目录。逐格对照时另开
一个离线模型，仅用于测试。

网关复用项目及共享目录的路径检查，限制为 128 MiB 内的 UTF-8 Markdown。
在同一文件句柄上先校验内容、计算摘要，再分块传输。文件身份和时间戳变化
会中止传输。最多并行两个请求，每个请求的待接收队列最多两个 128 KiB 块。
接收端校验完整长度及 SHA-256 后才交给控件，只授权临时目录中的只读文件。
取消和替换释放旧响应及临时文件。仍需读取原文两遍、存储一份私有副本。
本次没有测试网络文件系统、相对资源、批注或保存冲突。

Ubuntu 26.04.1 私有 Wayland 单次结果如下。网关阶段包含启动、拒绝两次越界
读取、传输、关闭及逐字节复核。真实稿补丁组还传输了一份 4,212,650 字节的
取消测试样本。控件就绪时间从收到授权后另计。各行不构成同条件性能对比。

| 输入 | 临时长行补丁 | 网关阶段 | GTK 首次就绪 | 结果 |
| --- | --- | ---: | ---: | --- |
| 33,574,894 字节，CRLF 表格 | 无 | 1,588 ms | 1,969 ms | 第 9、9909、19816 行逐格一致，Source 到达第 19818 行 |
| 15,393,870 字节，实际评审稿副本 | 无 | 1,783 ms | 索引失败 | 完成传输后报 `A table row exceeds the prototype event budget` |
| 同一评审稿副本 | 有 | 1,931 ms | 1,702 ms | 第 1810–1815 行逐格一致。取消索引后保留第 1812 行，关闭及替换均通过 |
| 209,156 字节，长单元格 | 有 | 916 ms | 82 ms | 取消和替换时已分别写入 57,108 和 24,340 字节，最终复制 203,303 字节 |

小文档的四档截图中，420 像素处仍有工具按钮被裁切，GTK 报告最小宽度 669。
32 MiB 表格上需要 693 像素，可用宽度为 657。长行补丁只用于临时解包目录。
绑定版本、长行和窄栏问题尚未解决。不能据此将外部 GTK 控件切为默认阅读器。

### 复测

普通 CI 无需 MarkNoria 私有交付即可运行两端各三项单元测试，覆盖请求身份、
共享路径与撤权、类型和 UTF-8 边界、文件替换、限流、取消、断流和摘要校验。
未启用特性时另有一项路由不可用测试。真实控件联调需要固定交付、私有
Wayland 测试依赖和离线 Cargo 缓存。请单独构建验证网关，避免覆盖安装包。

```sh
cargo test --locked --offline -p codex-thread-studio --bin codex-thread-studio --no-default-features --features reader-sdk-check export_
cargo test --locked --offline --manifest-path native/gnome/Cargo.toml --lib --features reader-sdk-check sdk_snapshot::
cargo test --locked --offline -p codex-thread-studio --bin codex-thread-studio --no-default-features markdown_export_is_absent
sdk_target="${CARGO_TARGET_DIR:-target}/gateway-sdk-check"
cargo build --locked --offline -p codex-thread-studio --no-default-features --features reader-sdk-check --release --target-dir "$sdk_target"
gateway="$sdk_target/release/codex-thread-studio"
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --interrupt --interrupt-index --line 5 --verify-table-line 5
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --document "$CRLF_TABLE" --line 19818 --verify-table-line 9 --verify-table-line 9909 --verify-table-line 19816
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --experiment "$PATCH" --long-table --cell-dialog --interrupt
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --interrupt-index --experiment "$PATCH" --document "$REVIEW_MD" --line 1812 --verify-table-line 1810 --verify-table-line 1811 --verify-table-line 1812 --verify-table-line 1813 --verify-table-line 1814 --verify-table-line 1815
```

`CRLF_TABLE` 来自 `scripts/smoke-gnome-release-large.py` 生成的 `large-crlf.md`。
`PATCH` 是下文记录的本地实验文件。移除真实稿命令的 `--experiment "$PATCH"`
及 `--interrupt-index` 可复现原版超限。下文使用安装包网关的命令及两次索引
测量均为旧实现记录，需配合 Studio 提交 `8f61d6d` 的脚本和网关。

## 2026-12-20 GTK 控件索引中断

新增的 `--interrupt-index` 在 Linux 上使用实际索引进程。它和
`--interrupt` 分别验证控件索引与网关导出，可以组合。宿主只交付完整的
只读快照。等待本测试启动的子进程为指定快照写出非空行号索引，且完整
索引尚未生成时，再调用公开的取消、关闭或替换命令。此观测使用 Linux
`/proc` 和 M4 的缓存文件名，仅用于验证固定交付，生产代码不依赖这些细节。

使用 Ubuntu 26.04.1 的独立 Mutter Wayland 会话和安装包网关。初测只确认了
子进程启动，以下复测增加了部分索引文件的检查。每次中断的候选文档均为
4,212,650 字节、经 34 次读取生成的独立快照。时间为单次调试构建下从发出
命令到观察到旧进程消失、再到状态稳定且临时索引删除的累计毫秒数。

| 原文档 | 取消 | 关闭 | 替换 |
| --- | --- | --- | --- |
| 93 字节，M4 原始源码，对齐 GTK 绑定 | 42 / 52 | 41 / 44 | 42 / 111 |
| 15,393,870 字节，另加临时长行补丁 | 36 / 104 | 25 / 32 | 45 / 1687 |

取消后保留原文档标识和 Source 行号，分别为第 5 和 1812 行。公开状态中
仍有 `Cancelled` 标记。关闭后清空文档。替换从尚未完成的打开操作转向
原始快照，新文档标识变更，版本一致，显示 Preview。每次旧请求都只收到
一次取消结果，测试退出后无残留快照和阅读器索引。真实报告副本的第
1810–1815 行通过逐格检查，原稿哈希未变。

```sh
gateway="$BUNDLE/codex-thread-studio-gateway"
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --interrupt --interrupt-index --line 5 --verify-table-line 5
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --interrupt-index --experiment "$PATCH" --document "$REVIEW_MD" --line 1812 --verify-table-line 1810 --verify-table-line 1811 --verify-table-line 1812 --verify-table-line 1813 --verify-table-line 1814 --verify-table-line 1815
```

固定交付仍报告表格工具栏最小宽度为 669 像素。长行补丁只应用到临时
解包目录。此项验证不解除绑定、长行、窄栏及重复索引的集成限制，未改动
普通构建和本地验收包。

## 2026-12-20 后台快照、取消和替换

再次核对了 #36 和 `native-desktop`，开发分支仍为 `15db75c`。沿用固定
交付 `667e3ec`、下文的绑定版本和同版工作进程。此节仅覆盖
`reader-sdk-check` 和临时消费程序。普通 Studio 不启用该特性。

现在先显示原生窗口，再在后台通过网关读取。每个面板最多处理一个请求、
等待一个新请求。关闭或替换会丢弃接收端，旧结果无法进入新控件。已发出的
打开操作先等网关返回阅读器 ID，随后执行关闭。索引和分段读取可中断。
如果网关没有响应，新的读取仍可能等待打开或关闭请求超时。
宿主只把校验过的最终只读副本交给控件，独立检查按 16 KiB 分段比对内容。

- 首轮测试同时测量首帧与读取，观察到最大 403 毫秒间隔。此范围无法区分
  初次绘制和网关读取。随后从 GTK 的首次绘制回调开始单独计量后续操作。
- 未改动的 M4 源码在对齐绑定后通过 93 字节文档的第 5 行测试。分别在
  4 MiB 文件的第一段之后取消和替换，关闭后无残余快照。检查四个分栏宽度
  时，420 和 500 像素的表格工具栏部分操作被裁切，GTK 报告最小宽度为 669。
- 真实评审稿使用下文记录的临时长行补丁。在 15,393,870 字节副本前，
  两次中断都发生在旧文件的第一段之后。窗口首次绘制用时 1,107 毫秒。
  随后网关启动、权限校验、中断、最终文件的 132 次读取、关闭和内容比对
  共用时 1,628 毫秒。5 毫秒定时器触发 321 次，最长间隔按整毫秒计为 5。
  后续控件首次就绪另用 1,680 毫秒。源码切回后 412 毫秒确认第 1812 行
  可见，第 1810–1815 行逐格匹配。原稿摘要不变。均为单次开发构建观测。

单元测试另外检查网关尚未返回打开结果时取消、索引无响应时主动关闭、
替换排队请求、清理未领取的副本，以及文件摘要错误时拒绝交付。

```sh
cargo test --locked --offline --manifest-path native/gnome/Cargo.toml --features reader-sdk-check --lib sdk_snapshot::
gateway="$BUNDLE/codex-thread-studio-gateway"
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --interrupt --line 5 --verify-table-line 5 --snapshots "$NEW_OUTPUT"
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --interrupt --experiment "$PATCH" --document "$REVIEW_MD" --line 1812 --verify-table-line 1810 --verify-table-line 1811 --verify-table-line 1812 --verify-table-line 1813 --verify-table-line 1814 --verify-table-line 1815
```

本节只验证复制阶段的取消。控件索引中断见上节。远程文档、相对资源、
批注与编辑冲突仍需验证。重复索引、绑定和长行限制仍在。主程序继续使用
现有原生阅读器，未引入外部源码、运行时或新的普通构建依赖。

## 2026-12-20 通过 Studio 网关读取只读快照

重新核对了 [#36](https://github.com/messon007/marknoria/issues/36) 和开发分支。
固定交付仍为 `667e3ec`，开发分支仍为 `15db75c`。以下结果仅适用于
固定交付，沿用下文独立 Cargo 清单对齐绑定。普通构建不启用
`reader-sdk-check`，也不打包外部 GTK 控件或实验补丁。

新增 `--gateway` 路径复用 Studio 的网关启动、项目授权、索引和源码请求。
先确认项目外的直接路径和符号链接均返回 403，再以只读方式打开项目中的副本。
每次分段读取都绑定文档 ID，检查版本和字节范围，按顺序写入独立私有目录。
整份文件的 SHA-256 必须匹配索引版本。读取结束后关闭网关会话。
控件只获得新副本的只读 FileGrant，测试核对了控件报告的版本、长度和编辑权限，
并在关闭控件后确认副本已删除。测试目录、用户配置和剪贴板均使用隔离环境。

| 输入 | 通过网关后的控件表现 |
| --- | --- |
| 93 字节，原始 M4 | 第 5 行可见。GTK 仍报告工具栏要求 669 像素，实际只有 657 像素。 |
| 15,393,870 字节，原始 M4 | 网关分 132 次读完，内容一致。控件仍报 `A table row exceeds the prototype event budget`。 |
| 同一评审稿，实验补丁 | 25 个标题，源码切回预览后 457 毫秒确认第 1812 行可见。第 1810–1815 行逐格一致。 |
| 209,156 字节合成稿，实验补丁 | 3 次读取，全文对话框复制 203,303 字节，GTK 主循环最大间隔 13 毫秒。 |

计时来自一次开发构建，源码切回时间不包含首次网关索引或文件复制。
该次联调程序在展示界面前等待快照，并由控件重新索引。该方案验证了授权和
字节一致性，仍有重复索引和临时磁盘开销。正式接入前还需解决下文列出的
依赖、行预算和界面问题，并验证取消、相对资源、远程文档、编辑冲突和批注。
下面第二条命令用于复现上游限制，预期失败。实验补丁摘要见下文。

```sh
gateway="$BUNDLE/codex-thread-studio-gateway"
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --line 5 --verify-table-line 5
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --document "$REVIEW_MD" --line 1812
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --experiment "$PATCH" --document "$REVIEW_MD" --line 1812 --verify-table-line 1810 --verify-table-line 1811 --verify-table-line 1812 --verify-table-line 1813 --verify-table-line 1814 --verify-table-line 1815
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --gateway "$gateway" --experiment "$PATCH" --long-table --cell-dialog
```

## 2026-12-20 固定交付与开发分支复核

通过 GitHub 只读核对了 [M4 交付说明](https://github.com/messon007/marknoria/issues/36#issuecomment-6811932118)
和 [关闭说明](https://github.com/messon007/marknoria/issues/36#issuecomment-6812403507)。
`native-desktop` 的 [15db75c](https://github.com/messon007/marknoria/commit/15db75c813aea6b3df908f6e3a04ecdab7fb8313)
比交付版 `667e3ec` 多 14 个提交，涉及批注、排版、小文档预览和表格工具栏等。
本机只读检查了同一提交的文件，未修改另一个项目的工作树。

- `native/linux/Cargo.toml` 与固定交付版相同，仍指定 gtk4 0.10.1、
  libadwaita 0.8.1 和 sourceview5 0.10.0。Studio 原生分支使用
  0.11.5、0.9.2 和 0.11.2。
- `src/core/mod.rs` 中表格行超限分支和预算未变，仍使用 128 KiB 的
  `MAX_HTML` 和 16,384 的 `MAX_EVENTS`。预算按投影模式检查事件权重或原文跨度。
- 此次仅复核源码，未对开发快照执行固定包验收。继续复用 Studio 已集成的
  Rust 阅读器和 GTK 控件。后续对兼容版本的固定交付复跑下文的长行、窄栏、
  全文复制和源行定位检查，再决定是否接入外部 GTK 控件。

## 2026-12-20 全文对话框和复制

同一份 209,156 字节合成稿已在两个程序中完成验证。共用样本和
AT-SPI 操作位于 `scripts/test-support/long_cell.py`。剪贴板只从测试进程
拥有的隔离 Wayland 会话读取。两端均获得第 6 行第 2 列的完整结果，
逐字匹配 203,303 字节，包括 1,899 个换行、中文和 emoji。文件内容保持不变。

- M4 使用下文固定的临时实验补丁及配套工作进程。程序从源码返回预览，
  核对相邻三行，激活 View full cell，检查对话框位置和只读全文，
  再点击对话框内的 Copy cell 并关闭。首次测试按名字查找按钮，
  读到了首列的 339。后续测试把操作范围限制为当前对话框并等待剪贴板更新。
- 单次开发构建中，自动化从激活按钮到读取全文用了 4,788 毫秒。
  在打开、读取、复制、关闭的整个阶段，GTK 主循环最大间隔为 37 毫秒。
  这项自动化计时包含进程间查询和长文本传输，无法据此确定首次绘制时间。
- Studio 正式构建通过独立的 `--phase long-cell` 检查。其全文窗口分页，
  从末页复制也能得到全部文本。详见[原生版验证记录](../../gnome-native-status.md#r43-multiline-table-cells--2026-12-20)。

```sh
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --experiment "$PATCH" --long-table --cell-dialog
python3 scripts/smoke-gnome-interface.py "$BUNDLE" --phase long-cell --output "$QA"
```

上述检查未验证系统桌面剪贴板、富文本链接或批注高亮。
原版 M4 的绑定与行预算问题仍需上游交付解决。实验补丁未随正式包分发。

## 2026-12-20 大表格和窄栏复测

继续使用下方的 M4 固定交付和同版工作进程。Studio 只新增验收工具。
候选修复在外部临时解包目录内验证，未修改上游仓库、Studio 正式依赖或 Web 桌面。
验收程序默认使用原始源码，另建测试清单对齐宿主绑定。

| 环境和输入 | 实际结果 |
| --- | --- |
| 原始源码，93 字节小文档 | 第 5 行可见。表格工具栏最少需要 669 像素，当时只有 657 像素，GTK 报告布局警告。 |
| 原始源码，15,393,870 字节评审稿 | 索引失败，见下方记录。 |
| 仅放宽独立原生行预算并拆分文本 | 可逐格读出第 1810–1815 行，但第 1812 行首次排版时定位超时，350 毫秒定时器约 4.25 秒后才执行。 |
| 再限制单元格预览并允许工具组换行，209,156 字节合成稿 | 通过第 5–7 行，包含 1,900 段内容、中文、emoji、CRLF 和相邻行。源码返回后 216 毫秒确认第 6 行可见。 |
| 同一实验，实际评审稿私有副本 | 首次就绪 2,595 毫秒，25 个标题。源码返回预览后 414 毫秒确认第 1812 行可见。六行三列逐格一致，最大显示值为 215,284 字节。 |

时间来自 Ubuntu 26.04.1 独立 Mutter Wayland 上的单次开发构建。
源码返回时间包含工作进程请求和布局。工具另做独立索引验证，未计入该时间。
通过 `CellRevealed` 核对表、行、列和可见性，窗口宽度为 700、500、420、920
逻辑像素。只读文件退出前后 SHA-256 一致。截图人工检查工具栏，未发现实验组的 GTK 布局警告。

实验仅允许单行原生表格使用独立的 512 KiB 转义缓存，结构化响应仍限
256 KiB，HTML 和通用单元格接口仍限 128 KiB。超过 16 KiB 的单元格在表内
最多显示 192 个 Unicode 码点和四段文字。完整值从结构化列投影读取。
核心库 192 项测试和 GTK 的完整单元格命令测试通过。此前未验证的对话框及私有剪贴板已在上方补测。
系统桌面剪贴板、摘要中富文本链接和批注高亮尚未验证。极长行仍可能令整张表每页仅显示一行。
正式接入需等待上游固定交付，包含统一依赖、匹配的工作进程和通用修复。

```sh
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --line 5 --verify-table-line 5
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --long-table
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --experiment "$PATCH" \
  --long-table --snapshots "$NEW_PRIVATE_DIRECTORY"
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --experiment "$PATCH" \
  --document "$REVIEW_MD" --line 1812 \
  --verify-table-line 1810 --verify-table-line 1811 --verify-table-line 1812 \
  --verify-table-line 1813 --verify-table-line 1814 --verify-table-line 1815
```

第二条命令用于复现旧版失败。后两条需要 GNU patch 和独立的本地实验文件，
SHA-256 为 `066fe829c3b79402677f2cbb1f3113603a09995114ccac9336a0c1aa7ad662f0`。
行内容核对仅适用于两端带竖线、单元格为纯文本及 `<br>` 的测试数据。
截图选项会保存文档内容，默认关闭。新建的输出目录仅当前用户可访问。

## 2026-12-19 M4 固定交付与 GNOME 宿主兼容性

在 Ubuntu 26.04.1 的独立 Wayland 会话里，使用固定交付
`667e3ec0beee0a3c0a64269a5173fd7908ac8284`。只读核验 1,564 个源码包文件和
17,058 个离线依赖包文件。源码 SHA-256 为
`685fb8a694f5b4e198d730b161f8e0eb032b5fc5aed203f78cc4071abcc9ec8e`，
依赖归档为 `af707e2f3dc6688aad806207ea5e179f44a9e570ba0f372a6caea0b5a798d46d`。
另一个本地开发快照 `15db75c` 还有后续变更，不能据此推断它的验收结果。

原始发布包指定 gtk4 0.10.1、libadwaita 0.8.1 和 sourceview5 0.10.0。
与 Studio 一起解析时，Cargo 拒绝两套 gtk4-sys 同时链接 gtk-4。
独立测试清单将绑定对齐为 0.11.5、0.9.2 和 0.11.2，保留解包后的 Rust 源码。
测试程序把 Studio 的真实消息组件和 ReaderWidget 放进同一个 GTK 分栏，
显式指定同一版本的工作进程，使用公开 API 给私有副本授予只读权限。

- 小样本通过预览、源码、第 7 行定位、返回预览、关闭和文件内容不变检查。
- 实际 15,393,870 字节的测试用例评审稿在索引阶段失败，报
  `A table row exceeds the prototype event budget`。第 1812 行有 221,824 字节。
  未能执行第 3322 行的跳转。宿主集成目前仍有阻碍。
- Studio 自带的旧版 Rust 索引器已为原生表格增加独立预算。
  [当前记录](../../gnome-native-status.md)列出实际文件的复测范围。
  新版 GTK SDK 没有打入 Studio 安装包，原 Web 桌面不依赖此检查。

复测需要受信任的 M4 交付目录、GTK 开发库、Mutter、D-Bus 和已缓存的 Cargo
依赖。脚本先验证校验程序哈希并校验归档，在临时目录生成独立测试工程。
测试使用本机离线 Cargo 索引解析联合依赖，未证明离线伴随包覆盖宿主的新版本。
普通构建和运行无需此交付目录、私有凭据或相邻仓库。

```sh
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY"
python3 scripts/check-gnome-marknoria-sdk.py "$M4_DELIVERY" --document "$REVIEW_MD" --line 3322
```

下一次固定交付需要验证统一绑定、长表格索引和源码映射。正式接入还需要
网关授权、远端文档隔离、批注、编辑冲突、资源限制和可独立安装的工作进程。
小样本通过仅说明指定路径可以运行。以下 M0/M1 结论保留原有时间范围。

## M0 / M1 消费方验收

2026-11-10。范围为 Studio 的独立 GNOME 分支；不修改 Web main、不开始 Studio 集成或 M2。此记录区分工程审查、实际运行与用户体验审批。

## 结论

- **M0：工程审查通过。** 审计、公共层前置缺口、包/宿主边界、分阶段差异及可重复生成的性能基线具备交付内容。复核原始 `1029185` 的审计，不能只以当前精简文档替代历史提案。
- **M1：基础 SDK 与已执行测试通过；暂缓标为完整验收完成。** 搜索清空/错误反馈存在实际实现缺口；Source/代码语法高亮未接入；并列控件尺寸及示例关闭按钮不符合本分支规范。需要修复或由用户明确确认延期，随后针对性复验。
- 这不否定已完成的 SDK 架构及性能工作，也不把 M2 的完整表格/图表、M3 的编辑、M4 的固定包/集成提前当作 M1 阻塞。

远端 `native-desktop` 经 gh 查询为 `5b97971a182ce9692b53b577c2397b8c362e09f7`；本地交付工作树同提交且无修改。GitHub 连接器返回404，使用已登录 gh 只读查询 [issue #36](https://github.com/messon007/marknoria/issues/36)。issue 仍 OPEN，交付评论也将用户审核与实现完成分开。本次未修改 issue/复选框。

## 功能与契约问题

### 1. 搜索缺少清空操作，输入错误被默认工具栏吞掉（P2）

证据：[公共 search](https://github.com/messon007/marknoria/blob/5b97971a182ce9692b53b577c2397b8c362e09f7/native/linux/src/sdk/mod.rs#L646) 对空字符串直接返回 Invalid；没有另一个公开 clear-search 命令。默认 [ReaderChrome](https://github.com/messon007/marknoria/blob/5b97971a182ce9692b53b577c2397b8c362e09f7/native/linux/src/sdk/chrome.rs#L287) 只接 activate，并用 `let _ =` 丢弃结果，没有连接搜索清空动作。

因此完成有效搜索后，清空输入框不会重置 SDK 中的 query/current/total 与高亮；再按 Enter 也只产生被丢弃的 Invalid。超过256 UTF-8字节的查询同样没有反馈。中文查询应按字节限制反馈，不能用256字符输入限制冒充。

已在额外的实际 GTK 诊断宿主中复现：向默认 SearchEntry 设置 needle 并触发 activate，完成后清空再 activate，弹层仍显示1 / 3，正文高亮仍在，公共 state.query 仍为 needle。直接 search("") 返回 Invalid。这里使用控件信号和 Inspector 式检查，不冒充物理键盘/鼠标覆盖。交付的24项宿主测试使用公共命令验证搜索，没有覆盖这条默认工具栏清空路径。

修复要求：提供公开清空契约；清空取消/失效化旧搜索及待定位结果，重置计数/高亮但保留阅读位置；默认工具栏调用它。处理同步 Invalid/Busy 等结果，保持清晰反馈或禁用策略。补充搜索→清空、搜索进行中清空、非法长查询，以及自定义宿主与默认 chrome 的一致性检查。

### 2. Source 与 Preview 代码块没有语法高亮（P2 / 范围缺口）

证据：SDK [Source surface](https://github.com/messon007/marknoria/blob/5b97971a182ce9692b53b577c2397b8c362e09f7/native/linux/src/sdk/mod.rs#L86) 虽使用 GtkSourceView，但打开/换页时只设置文本，没有设置语言或应用核心语法样式；SDK 的 `highlight_search` 仅实现搜索命中高亮。[Preview Code](https://github.com/messon007/marknoria/blob/5b97971a182ce9692b53b577c2397b8c362e09f7/native/linux/src/sdk/render.rs#L54) 忽略 language，只生成转义后的等宽文本。

本次查看的 Source 实际截图也是纯文本显示；额外GTK诊断中实际 Source buffer 的 language 属性为 None。原需求要求保留源码高亮，M1 提供 Source，但能力矩阵没有将此项明确延期。不能把“采用 GtkSourceView”视为已经实现高亮，也不能把搜索高亮当作语法高亮。

修复要求：复用已有共享语法能力，明确有界窗口从文件中部开始的上下文策略；覆盖 Markdown、代码文件和 fenced code，验证浅/暗主题、源偏移与响应预算。若维护方认为应放到后续里程碑，需明确列出并由用户确认，不能默默遗漏。

## 本次实际验证

| 项目 | 结果与边界 |
| --- | --- |
| 包边界 | `marknoria-gtk` 独立 Cargo workspace，root exclude；默认没有 standalone；核心不依赖 GTK |
| 源码独立快照 | 从固定提交 git archive 到私人 review 目录，不修改 MarkNoria 开发工作树 |
| 独立消费者 | 原样复制公共 embedded.rs；关闭 SDK 默认特性，独立 workspace/锁文件，offline locked cargo check 通过；复用 registry/build 缓存，重新生成 shared assets；不是 M4 全新机器/固定分发包验收 |
| 公开 GTK 回归 | 实际自有 GNOME Wayland 会话：24 checks 通过；两实例、Preview/Source、原行号、BOM/CRLF/非BMP字节选区、大小写/计数、取消/替换/重入/销毁、超长行有界窗口及恢复 |
| 真实大文档 | 用户指定目录的 tests.review.md，27,278,041 bytes，13 tables、17 headings；SDK descriptor 为8,999 source lines。首开、Source中部/末尾、返回Preview、窄窗/大字/文档暗色、重开/关闭完成 |
| 视觉检查 | 实际查看公开宿主 Source 截图、真实文件首屏、表格中部、窄窗暗色；不是SVG稿或仅看成功断言 |
| 文件与清理 | 测试只读授权；原文件hash未变；owned cache关闭清理通过；隔离显示/私有总线，不操作用户登录桌面 |

真实文档 SHA-256：`9daa9c98aef5b0629466427759eb3222be2e56eb9fe78f519b8aa96a5d5058d1`。未将真实内容/截图提交或上传。

首轮编译因验收环境遗漏系统 pkg-config 搜索路径而失败；补齐提取SDK与系统路径后通过。失败日志保留，此项不是上游缺陷。

GUI复验使用交付的release二进制，不宣称本次重新构建了这些release文件；reader-benchmark和worker的hash与上游最近三次benchmark记录一致：

- m1-check：`295c814a2bef339cc9b2826f77e86d54b9b05a4c979f6bb24e82832acf2c732e`
- reader-benchmark：`cdf250be1da180acd87109f5df558f9d007bbe015264560167eb799aef31754d`
- worker：`4afbec8dd92ceb5e33fb94093b012431d993b406ce0111ec1ef7f3bf62279e58`

## 真实文件性能观察（单次）

| 指标 | 观察值 |
| --- | ---: |
| 索引 | 339.6 ms |
| Ready 后首个映射帧观察 | 439.1 ms |
| Source中部定位 | 39.7 ms |
| 返回中部Preview大表页 | 42.8 ms |
| 同进程重开Ready观察 | 364.1 ms |
| 进程族采样峰值RSS / PSS | 437,072 KiB（426.8 MiB） / 344,517 KiB（336.4 MiB） |
| 首开阶段最大heartbeat间隔 | 63.4 ms |
| 中部表格阶段最大heartbeat间隔 | 21.6 ms |
| 含启动的全程最大heartbeat间隔 | 730.8 ms |
| 关闭清理观察 | 10.1 ms |

这是一次应用冷开、未清OS页缓存的记录；不是p95、普遍性能保证或启动到用户看见内容的计时。阶段耗时受10ms轮询、请求边界和截图影响；heartbeat是调度代理，不能冒充主线程任务的精确耗时。PSS逐进程采样、RSS进程族合计，均可能漏掉瞬时峰值。

独立24项功能测试的另一份30MiB生成样本，本次open观察约2.56s；它与三份原M0基线的内容形态及计时边界不同，不能只挑0.44s宣称所有大文件都在半秒内打开。

真实表格中部页仅显示第525–528行（共5027行），窄窗暗色末页显示第5027行。这证明按需投影而非挂载完整大表。长单元格占据大面积、基本表格缺少完善列筛选/独立分页等，仍是M2验收重点。截图不支持当前表格体验已达到最终要求的结论。

## 保留的阶段边界

- 已明确的M2/M3缺口：完整表格控件/SQL/图表/数学/资源、Edit/保存冲突、持久批注、更多格式。Preview精确跨块选区也未完成，当前Approximate标注是诚实的。
- 现有超过128KiB不可分割Markdown块会拒绝；64KiB结构文本限制可触发Source回退。这是块大小限制，不是“支持30MiB”能消除的限制。
- 当前独立消费者是本地路径源包+缓存验证；公共固定包、离线清单/许可、干净机器和Studio实际集成归M4。
- IME、完整辅助技术/高对比度、20次循环内存趋势及完整Web/GTK等价尚未验收。M1的普通键鼠测试不覆盖这些项目。
- 未改Studio/MarkNoria应用代码，未发布评论、关闭issue、提交/推送或合并分支。此次评审不授权自动开始下个开发里程碑。


## 界面规范专项验收

依据本分支 AGENTS.md 的 GNOME/R4.3 规范及原版界面约定。使用交付SDK rlib编译私人诊断宿主，保留默认 ReaderChrome；宿主挂一个关闭按钮/一个页尾。按1100、640、360逻辑像素宽度、浅色、宿主全局暗色、16pt系统字体逐一实际渲染。该宿主没有替换SDK内部按钮/CSS，也不是Studio最终界面。

检查工具包括 GTK allocation、实际PNG、控件状态与 Inspector 式只读遍历。只在测试程序中观察子控件/缓冲属性，不能把这些私有查找做成Studio适配实现。首次截图漏绘宿主背景，透明区域被查看器显示为黑色；已修正为绘制实际GTK背景并重跑，只以 corrected-capture 为视觉依据，不把采集缺陷归因于SDK暗色主题。

| 检查项 | 本轮结论 | 责任/处理 |
| --- | --- | --- |
| 首行布局/收窄 | 所测360/640/1100宽度均未换成第二行；长文件名省略，窄栏切模式菜单和溢出菜单 | 已验证基本自适应；尚未验证所有长本地化标签和更大辅助字体 |
| 单一关闭/页尾 | SDK没有自行再添加关闭按钮；宿主可提供唯一关闭和页尾 | 架构符合。不能把benchmark故意没有关闭按钮当产品缺陷 |
| 工具按钮与宿主关闭对齐 | **不符合**：默认chrome内按钮y=6、高36；示例同式挂载的关闭y=0、高48。中心相同但顶边/高度明显不同 | SDK示例/宿主组合规范需修正：外部close使用同类尺寸/valign，统一header内边距；不是要求SDK接管关闭 |
| Preview/Source并列尺寸 | **不符合**：实际分配宽90/82，高36；共享模式组没有统一宽度 | 默认chrome用同组等宽分配并适应本地化，不硬编码90px |
| 窄栏图标辨识 | **需要修改设计**：Reading mode和Contents是相邻的相似列表图标；另有Reading settings与More reader actions两个不同菜单 | 明确模式当前态/不同图标语义，优化分组；保持入口可达，避免只凭tooltip猜含义 |
| 暗色与大字 | 宿主ForceDark下正文和控件跟随暗色，640宽/16pt字体可换行，无观察到的主要控件溢出 | 先前真实文件benchmark的“白标题栏＋暗正文”是明确文档级theme override，不能当全局暗色失败 |
| 搜索反馈 | **不符合**：空搜索框、1 / 3与旧正文高亮同时存在；状态不一致 | 功能问题1，先修正再验收视觉反馈 |
| 无效按钮状态 | **存在代码缺口**：overflow页导航按钮未复用普通页箭头的sensitive状态；搜索前后按钮亦未按零结果禁用，同步错误被忽略 | 默认chrome需统一状态绑定；此项有代码证据，尚未补全每个popover的真实指针输入回归 |
| 阅读区密度 | 小型25行/约0.8KiB测试文档被分成4个projection pages；首屏只有标题和一段，屏幕下部大片空白 | 功能可用但阅读编排未达最终要求；后续有界连续/多页视窗应按可视区供给上下文，不能靠装入全文件解决 |
| 真实大表 | 内容左对齐；短标识列垂直居中于很高的长单元格，难以关联行；缺乏完整表格工具 | M2明确需要优化行对齐、列筛选、宽度/换行与分页，不在M1假装已验收 |
| 字体/源码高亮 | 系统字体可放大；Source语言None，代码仅等宽 | 高亮问题2；字体继承不能替代语法高亮 |
| 原版顺序/图标/全高目录 | 默认SDK顺序、图标与Studio原稿不同，默认目录是popover而非全高侧面板 | SDK允许不用默认chrome，经公共状态/命令由Studio绘制。集成前实现原版顺序/图标和全高目录，不能直接把默认示例当最终Studio交付 |
| 焦点/辅助技术 | 原24项测试覆盖部分真实键鼠；额外控件截图有焦点态 | 不能由此宣称完整Tab序列、IME、屏幕阅读器或高对比度已验收 |

关闭按钮/模式组的尺寸问题是当前示例与公共默认chrome的改进项。Studio独有的会话标识、图标顺序、右栏占比及全高目录属于宿主设计验收，不要求MarkNoria复制聊天应用。相反，搜索状态、控件分组、默认错误反馈和通用阅读编排属于可复用SDK的质量要求。

**界面专项结论：部分满足，不能判为符合全部规范。** M1在完整签收前至少应闭合搜索反馈、语法高亮范围、按钮尺寸与无效状态；窄栏模式辨识应提交修订。表格和连续视窗的完整体验继续作为后续里程碑门槛，未经用户审核不自行开始开发。
