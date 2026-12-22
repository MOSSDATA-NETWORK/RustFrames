# RustFrames

[![Windows](https://github.com/MOSSDATA-NETWORK/RustFrames/actions/workflows/windows.yml/badge.svg)](https://github.com/MOSSDATA-NETWORK/RustFrames/actions/workflows/windows.yml)

**RustFrames 是基于 [limbo666/DesktopFramesPlus](https://github.com/limbo666/DesktopFramesPlus) 进行二次开发和 Rust 移植的 Windows 桌面整理工具。** MOSSDATA-NETWORK 独立维护，采用 Rust、Win32、Direct2D、DirectWrite 和 Windows Shell。

RustFrames is an independent Rust port and further development of [DesktopFramesPlus](https://github.com/limbo666/DesktopFramesPlus) by Nikos Georgousis (LIMBO666).

## 开始使用

Windows 10 / 11 x64，0.3.0-rc.8。从 [GitHub Actions](https://github.com/MOSSDATA-NETWORK/RustFrames/actions/workflows/windows.yml) 中选择一次成功的 main 构建，下载 Lite 或 Pro 的 Artifact，完整解压到有写权限的独立目录，双击对应 EXE。无需 .NET 或 WebView2。首次运行建议先看 [测试指南](TESTING.md)。

首次使用进入「选项」。新配置不预建分区，也不更改桌面文件或图标。右键托盘图标选择「选项」、再次启动同一版本或按 Ctrl + Alt + O 都可打开选项。双击托盘图标可切换全部分区的显示状态，无分区时直接打开选项。右键分区可临时查看后方桌面，10 秒后恢复。升级前请先从托盘退出旧版本，保留同目录的 .data 文件夹。

- **手动管理**可新建数据分区或映射文件夹。仅扫描不会自动建框或收纳标签。Ctrl 单击标题可重命名。可在「桌面与布局」启用 Ctrl + Shift 拖动绘制分区。
- **按规则整理**。先在「常规」新建数据分区，再设置匹配规则，目标从已有分区或标签中选择。例如建一个「休闲」分区，在条件类型选择「识别分类」，匹配值填「游戏」，目标选择「休闲」。点击「添加规则」并检查右侧预览，再确认应用。只识别出分类不会创建分区，也不会因为同名自动收纳。
- **保留桌面图标**。整理只添加引用，匹配项目的原图标、未匹配项目、此电脑和回收站保持原状。停止规则整理会保留手动分区和手动指定的项目。托盘「设置与恢复」中的全局隐藏须独立确认，重启不保留。
- 从 RC5 升级时会忽略旧版全局隐藏开关，停用自动移动，旧版自动生成的框不再显示。可用同名新建数据分区重新启用，再选择匹配规则。
- **实际移动文件**需另行设置「配置与规则 → 设置各分类的实际移动目录」。预览已有文件和自动处理新增文件是两个独立操作。修改目录后要重新启用自动移动。
- Ctrl + F 在选项中查找。应用后窗口保持打开，保存后关闭，取消放弃未应用的开关、主题和快捷键。立即执行的操作和独立对话框已确认的操作单独生效。
- 双击项目打开，拖动图标排序、改变分区并记住程序分类。从资源管理器拖入普通分区只添加引用。
- 拖动标题栏移动，从边缘调整尺寸。滚轮查看该分区的其他行，Ctrl + 滚轮切换桌面分区页。
- 右键 → 分区 → 新增或收纳标签。用标题栏的 ⇄ 切换。映射目录双击进入子目录，右键可以返回、筛选和排序。
- Ctrl + Alt + F 显示或隐藏，Ctrl + Alt + S 搜索。可在「快捷键」页修改这些组合。两个版本默认使用同一组快捷键，建议一次运行一个版本。
- 右键托盘 → 退出。关闭设置窗口不退出桌面程序。

## 两种版本

| 功能 | Lite | Pro |
| --- | --- | --- |
| 个人及公共桌面自动分类、文件夹映射、快捷方式、标签、搜索 | 支持 | 支持 |
| Fluent、极简玻璃、液态玻璃、模块卡片、隐形侧栏 | 支持 | 支持 |
| 分区颜色、尺寸、折叠、吸附辅助线、屏幕布局恢复、过渡动画、主题导入导出、独立主题和自定义预设 | 支持 | 支持 |
| 分类规则、记忆、撤销、按日备份、上游规则导入 | 支持 | 支持 |
| 目录内容抽样、可选开始菜单扫描、规则插件 | — | 支持 |
| 多工作空间、前台进程切换、壁纸取色 | — | 支持 |
| 便签、倒计时、重复提醒、系统监控和命令行 | — | 支持 |

### 映射、快捷方式和停靠

- 在分区菜单中选择屏幕边缘停靠、标题居中和数量显示。映射支持详细信息视图及按名称、大小、修改时间、类型排序。窄窗口会依次隐藏修改时间和大小。
- 在项目菜单选择「复制项目」，在普通分区粘贴为独立快捷方式。副本保存在数据目录的 links 中。移除引用不会删除该副本。系统属性可以编辑 .lnk 的目标、参数和图标。备份与工具页可检查失效的外部引用，断开的移动硬盘与网络目录也可能显示为失效。
- 从普通分区按 Alt 拖出，或按 Ctrl 拖至分区以外，可向资源管理器提供复制或链接。映射分区支持 Ctrl 逐项多选、Shift 范围选择、Ctrl + Shift 追加范围。按住选中项向外拖出可以复制或创建链接。普通分区接受拖入的文件路径作为引用。
- **真实文件操作**。映射菜单中临时允许拖入后，资源管理器会按 Windows 规则复制或移动文件，同盘拖放可能直接移动，按住 Ctrl 复制。此选项重启后关闭。映射项目的回收站操作需单独确认。若系统提示永久删除，务必核实目标。以上操作不受虚拟布局撤销保护。

### 外观与布局

右键分区，在「分区外观」里调整标题、边框、图标和间距。在「自动折叠」里选择跟随全局、开启或关闭。隐形主题保持收起行为。标签可直接切换、左右移动、重命名或拆出，修改显示名保留原有规则目标。

「分区行为」可调整折叠延迟、隐藏滚动条、设置新映射的默认视图及水印。空闲淡化和隐藏默认关闭，单独设置秒数后生效。系统输入恢复时显示分区，不改变资源管理器图标。关闭系统透明效果时跳过淡化。

查询单独分区外观可使用 `frame appearance get ID`。Pro 运行时支持 `frame auto-roll enable ID`、`frame auto-roll disable ID`、`frame auto-roll inherit ID` 和 `tab select ID INDEX`。分区从 1 编号，标签 0 代表主分区。

RC7 将复制、属性等命令归入「项目操作」，自动整理开关归入「智能整理」。设置中心按组展示选项，切页时批量更新控件。锁定、解锁或收起分区时复用已有窗口，避免其他分区重播入场动画。

RC4 参考 [apple-design-skill](https://github.com/dickwu/apple-design-skill) 调整了设置、规则编辑、外观滑块和右键菜单。界面可跟随 Windows，或单独选择浅色、深色。切换时可预览，取消会撤销未应用的改动。桌面分区的五套主题仍可独立选择。使用 Ctrl+F 搜索设置，Tab 移动焦点。关闭系统动画后，开关直接切换状态。确认操作使用 Windows 系统对话框。

分区标题栏支持数量标记、按钮悬停反馈和长标题省略。关闭 Windows 动画效果后，分区过渡和图标缩放也会停用。右键分区进入「外观与主题」。滑入、渐显、缩放、回弹可独立切换。液态玻璃仅在标题工具栏使用本地静态壁纸折射和边缘高光，文件内容区使用平稳底色。关闭 Windows 透明效果后分区变为不透明，高对比度模式跟随系统窗口背景和文字色。不会采集其他应用的画面。动态壁纸、不同显示器使用不同壁纸、非填充缩放时可能存在偏差。低功耗模式关闭折射、动画和部分动态采样。

导出主题只保存样式参数。导入 .theme.json 不会加载项目路径或便签。窗口可跨显示器移动，显示器工作区和 DPI 改变时按屏幕组合记录及恢复分区位置。

设置搜索用 Enter 逐项切换命中。集成与隐私页提供英文选项，重启生效。也可以将包中的 language.en.example.json 复制到数据目录，命名为 language.json，修改译文后重启。词典按原文匹配，在内置译文之后应用，未覆盖部分保留中文。诊断日志默认关闭，只记录时间、版本、事件和数量。手动检查更新会查询 GitHub 公开发布列表，不下载或运行程序。

### 分类规则

打开「智能整理 → 规则编辑与确认」选择匹配字段、添加或排序规则，右侧预览支持纠正单个结果。点击确认应用后保存。也可使用「编辑分类规则」批量输入。按行匹配，最先命中的一行生效。手动指定优先于自定义规则、分类记忆与内置分类。游戏和办公软件通过 .lnk 目标、参数、.url、程序版本信息、游戏路径及平台协议等本地信息识别，不会运行待分类程序。结果属于启发式判断，可手动纠正。普通文件夹按目录处理。Pro 对部分本地目录最多抽样 48 个子项。

```text
category:游戏 => 休闲
category:办公 => 工作
dir:合同 => 客户资料
dir:* => 文件夹
target:winword.exe => 办公
name:三角洲 => 游戏
ext:pdf & name:报价 => 报价单
path:\\SteamLibrary\\ => 游戏
```

内置 371 行游戏名称和别名记录。识别会结合 Steam 清单与库路径、Epic 的 .item 文件、GOG 与 Ubisoft 注册表、Windows 卸载信息、应用标识、引擎特征及快捷方式协议。其他启动器可能仅命中本地程序信息或名称库。评分只表示规则强弱，不是统计概率。游戏评分 85 以上归入游戏，55 至 84 列为疑似游戏，弱证据保留在待整理区。

「设置与恢复」也可导入 DesktopFramesPlus 的 frames.json 或 fences.json。支持单分区对象、分区数组、标签和当前页、分区外观、部分本地引用及目录映射。重复路径保留首个引用。Pro 还可导入纯文本便签，将上游七个内置插件标识映射到 Rust 组件。带参数的裸命令、网络地址、未知插件和终端命令不会导入。相对路径基于配置所在目录解析。

支持从原版 auto_organize.json 导入已启用规则的优先级、扩展名和名称条件，使用原规则名称作为分类。导入替换当前规则文本，可撤销。不会执行上游移动、覆盖或删除动作。

右键个人桌面上的项目可选择「实际移动到目录」。此操作会移动磁盘上的项目，限同一卷、目标目录已存在、无同名目标。只对确认已完成写入且可以安全移动的资料使用。不要选择游戏安装目录或软件依赖的目录。撤销实际移动与撤销布局分开。移动快捷方式只移动快捷方式本身。

### 可选的自动移动

**默认关闭。** 右键 → 智能整理 → 移动目标目录。具体示例如下。

```text
工作资料 => C:\归档\工作
图片 => C:\归档\图片
```

只处理明确命中规则且指向已有分区的项目。修改匹配规则后需重新授权自动移动。每行左侧是虚拟分类名称，右侧是桌面以外、同一固定磁盘上已经存在的目录。保存目录不启用移动。单独点击「启用自动移动」并确认后开始监听。清空输入并保存可以关闭。启用时已存在的项目不会批量搬迁，后续新出现或重命名的个人桌面顶层项目才参与。快捷方式、可执行文件、部分脚本、隐藏或系统项目、重解析点和过大目录会跳过。排除项不是完整的安装目录检测，务必只对明确属于个人资料的分类开启。

移动前检查打开占用和文件树属性，首次采样后至少再等待 15 秒稳定时间，提交前再次检查，遇到同名目标不覆盖。复制长期暂停、云同步或其他软件并发改写仍有风险。无匹配时保留原位。可从「撤销实际移动」恢复最近一次移动。恢复备份不会主动恢复自动移动授权。

### Pro

- 新增计算器、本机 IPv4、音频输出峰值、CPU 和磁盘队列、图片轮播及终端入口。单击计算器或图片分区输入算式或本地目录。图片支持 PNG、JPEG、BMP，默认每 10 秒切换。支持设置切换间隔、自动重新扫描、完整显示、居中裁剪和拉伸。终端打开独立 Windows 命令提示符，不自动执行配置内的命令。

- 在「Pro 工作空间」保存布局，按行填写前台程序规则，例如 `winword.exe => 工作`。名称对应已保存的布局。离开匹配程序时恢复原布局。
- 双击便签编辑 Markdown，Ctrl+Enter 保存，滚轮浏览。支持标题、粗体、斜体、任务清单、表格文本、删除线、代码和链接。点击 HTTP(S) 链接前会确认，不执行 HTML 或下载嵌入图片。右键设置提醒。例如 `30 10` 表示半小时后提醒，此后每十分钟一次，`2027-03-12 09:30 0` 表示本地时间的一次提醒。仅当前运行的工作空间会触发提醒。
- 「添加桌面组件」提供数字时钟、月历、倒计时、桌面概览，可添加多个实例。在「启用或停用插件」中控制扩展。
- 监控组件读取系统 CPU、内存、磁盘、网络、电池及单个 GPU 引擎的峰值。不可用的计数器显示横线。
- 插件目录支持 UTF-8 的 .rules 规则文件和 .widget.json 声明式组件。打开目录时会放入 sample.widget.json.example，将副本命名成 work.widget.json 再点重新加载即可。字段包括 title、template、color（RGB 整数）、every_seconds、rules。可用占位符包括 {date}、{time}、{weekday}、{calendar}、{system}、{remaining}、{items}、{games}、{folders}。规则排在自定义规则后。只安装可信来源的规则，尤其是配置实际移动时。插件不执行 DLL 或第三方脚本。
- Pro 正在运行时可执行以下命令。主题编号 1 到 5 按设置中心排列。

```powershell
.\RustFrames-Pro.exe show
.\RustFrames-Pro.exe hide
.\RustFrames-Pro.exe refresh
.\RustFrames-Pro.exe search
.\RustFrames-Pro.exe theme 2
.\RustFrames-Pro.exe profile "工作"
```

## 命令行和并行实例

### 命令行与版本冲突

Pro 的 `capabilities` 在 `data.writes` 列出需要 JSON 输入的命令。先读 `status` 或 `note read ID`，把结果中的 `profile` 和 `revision` 原样放到输入对象里。使用 `--input 文件名` 或 `--input -` 传入 UTF-8 JSON，请求上限 64 KiB。版本按整个实例的已保存配置计算。发生冲突时先重新读取并核对目标，分区 ID 可能已变化。自动工作空间激活、拖动或编辑期间不接受这类请求。

```powershell
# 示例假设第二个分区是便签
$read = .\RustFrames-Pro.exe note read 2 | ConvertFrom-Json
if ($read.ok) {
    @{profile=$read.data.profile; revision=$read.data.revision; text="`n新增记录"} |
        ConvertTo-Json | Set-Content note.json -Encoding utf8NoBOM
    .\RustFrames-Pro.exe note append 2 --input note.json
}
```

| 命令族 | 除 profile 和 revision 外的输入 |
|---|---|
| note append / replace | text |
| note alarm set / clear / snooze / postpone | set 使用 schedule，格式和界面一致。后两项使用 minutes |
| frame create / rename / move / resize | title 与 type（Data 或 Note）、name、x 与 y、width 与 height |
| settings set / frame appearance set | values 对象，字段见 settings schema 和 frame appearance schema |
| tab add / rename / move / select / remove | name、index 与 name、index 与 to、index、index 与 detach=true。拆出会保留项目 |
| item rename / reorder / remove | 当前分区内的 path，改名再传 name，排序再传从 0 开始的 to。移除只解除手动引用，规则仍可重新命中 |
| item move | path、from、to，按分区编号重分配引用，文件不移动 |
| portal view / filter / home / navigate | view 为 Details 或 Icons，filter 为扩展名，home 回到根目录，path 为根目录下的相对目录 |
| layout save / apply | save 指定 name，覆盖需 overwrite=true。apply 在命令行传快照名 |
| profile create / rename / switch | 名称作为命令行参数。重命名前先处理正在引用旧名称的自动切换规则 |

两个版本均可使用 `--help` 和 `capabilities` 查看命令。JSON 查询使用已保存配置，项目列表及整理预览会重新扫描。输出可能包含路径、规则或便签，请妥善保存。分区 ID 从 1 开始，增删分区后请重新查询。Pro 实时控制命令需要运行中的对应实例，并关闭设置及编辑窗口。

```powershell
.\RustFrames-Pro.exe --instance work
.\RustFrames-Pro.exe --instance work frame list | ConvertFrom-Json
.\RustFrames-Pro.exe --instance work frame lock 1
.\RustFrames-Lite.exe organizer preview | ConvertFrom-Json
```

命名实例使用单独的数据子目录和登录启动项，默认关闭热键，不控制系统桌面图标。实例名限 1 至 32 个英文字母、数字、短横线或下划线。普通 main 提交生成 Actions 工件。推送版本标签时，两版通过后由工作流发布 ZIP 和 SHA256SUMS.txt。候选标签发布为预发布版。

## 数据和边界

配置保存在程序旁的 RustFrames-Lite.data 或 RustFrames-Pro.data。按日保存旧配置，保留约 14 天，手动备份及撤销记录另存。**备份仅覆盖配置，不备份用户文件**。配置可能包含本地路径、便签和启动参数，请勿公开。升级前退出应用，保留数据目录。

应用通过 Shell 桌面窗口的层级定位、前台事件和 Explorer 重建通知保持分区位置，不向其他进程注入代码。不同 Explorer 版本、虚拟桌面、混合缩放及第三方壁纸环境的表现可能有差异。首选在桌面测试账号中验证。分发包未签名。

## 构建

使用 Rust stable MSVC、Visual Studio C++ 工具和 Windows SDK。

```powershell
cargo test --locked
cargo test --locked --features pro
cargo build --locked --release
cargo build --locked --release --features pro
```

本机构建使用相同输出文件名 target/release/rustframes.exe。Actions 分开编译、运行窗口测试并将两个版本重命名打包。

## 移植范围

当前为逐项移植的候选版本。选项按上游的十类导航组织，尚未覆盖原版全部设置、脚本与插件接口。详见 [逐项对照](PORTING.md)。

## 来源与许可

开发参考 [DesktopFramesPlus f2211ce](https://github.com/limbo666/DesktopFramesPlus/tree/f2211ce6f0733b537b7e8618be16287c00d74a72)。RustFrames 使用 [MIT 许可](LICENSE)。感谢 Nikos Georgousis 和 BirdyFences 原作者 HakanKokcu。仓库及分发包保留 [DesktopFramesPlus 许可](licenses/DesktopFramesPlus-MIT.txt) 和 [BirdyFences 许可](licenses/BirdyFences-MIT.txt)。
