# RustFrames

[![Windows](https://github.com/MOSSDATA-NETWORK/RustFrames/actions/workflows/windows.yml/badge.svg)](https://github.com/MOSSDATA-NETWORK/RustFrames/actions/workflows/windows.yml)

**RustFrames 是基于 [limbo666/DesktopFramesPlus](https://github.com/limbo666/DesktopFramesPlus) 进行二次开发和 Rust 移植的 Windows 桌面整理工具。** MOSSDATA-NETWORK 独立维护，采用 Rust、Win32、Direct2D、DirectWrite 和 Windows Shell。

RustFrames is an independent Rust port and further development of [DesktopFramesPlus](https://github.com/limbo666/DesktopFramesPlus) by Nikos Georgousis (LIMBO666).

## 开始使用

Windows 10 / 11 x64 测试版。从 [GitHub Actions](https://github.com/MOSSDATA-NETWORK/RustFrames/actions/workflows/windows.yml) 中选择一次成功的 main 构建，下载 Lite 或 Pro 的 Artifact，完整解压到有写权限的独立目录，双击对应 EXE。无需 .NET 或 WebView2。首次运行建议先看 [测试指南](TESTING.md)。

首次打开会扫描个人桌面和公共桌面。**默认只在分区内建立引用，保留 Windows 桌面图标和原文件**。希望只看到分区时，可以通过 Windows 桌面右键的「查看」切换「显示桌面图标」。退出软件后如有需要再手动打开该选项。

- 右键分区或托盘图标 → RustFrames 设置中心。再次运行同一版本也能打开设置中心。
- 双击项目打开，拖动图标排序、改变分区并记住程序分类。从资源管理器拖入普通分区只添加引用。
- 拖动标题栏移动，从边缘调整尺寸。滚轮查看该分区的其他行，Ctrl + 滚轮切换桌面分区页。
- 右键 → 分区 → 新增或收纳标签。用标题栏的 ⇄ 切换。映射目录独立显示，可在资源管理器中管理其中的文件。
- Ctrl + Alt + F 显示或隐藏，Ctrl + Alt + S 搜索。两个版本使用同一组快捷键，建议一次运行一个版本。
- 右键托盘 → 退出。关闭设置窗口不退出桌面程序。

## 两种版本

| 功能 | Lite | Pro |
| --- | --- | --- |
| 个人及公共桌面自动分类、文件夹映射、快捷方式、标签、搜索 | 支持 | 支持 |
| Fluent、极简玻璃、液态玻璃、模块卡片、隐形侧栏 | 支持 | 支持 |
| 分区颜色、尺寸、折叠、吸附、淡入、独立主题和自定义预设 | 支持 | 支持 |
| 分类规则、记忆、撤销、按日备份、上游规则导入 | 支持 | 支持 |
| 目录内容抽样、可选开始菜单扫描、规则插件 | — | 支持 |
| 多工作空间、前台进程切换、壁纸取色 | — | 支持 |
| 便签、倒计时、重复提醒、系统监控和命令行 | — | 支持 |

### 分类规则

打开「智能整理 → 编辑分类规则」。按行匹配，最先命中的一行生效。手动指定优先于自定义规则、分类记忆与内置分类。游戏和办公软件通过 .lnk 目标、参数、.url、程序版本信息、游戏路径及平台协议等本地信息识别，不会运行待分类程序。结果属于启发式判断，可手动纠正。普通文件夹按目录处理。Pro 对部分本地目录最多抽样 48 个子项。

```text
dir:合同 => 客户资料
dir:* => 文件夹
target:winword.exe => 办公
name:三角洲 => 游戏
ext:pdf & name:报价 => 报价单
path:\\SteamLibrary\\ => 游戏
```

支持从原版 auto_organize.json 导入已启用规则的优先级、扩展名和名称条件，使用原规则名称作为分类。导入替换当前规则文本，可撤销。不会执行上游移动、覆盖或删除动作。

右键个人桌面上的项目可选择「实际移动到目录」。此操作会移动磁盘上的项目，限同一卷、目标目录已存在、无同名目标。只对确认已完成写入且可以安全移动的资料使用。不要选择游戏安装目录或软件依赖的目录。撤销实际移动与撤销布局分开。移动快捷方式只移动快捷方式本身。

### Pro

- 在「Pro 工作空间」保存布局，按行填写前台程序规则，例如 `winword.exe => 工作`。名称对应已保存的布局。离开匹配程序时恢复原布局。
- 双击便签编辑。预览会去掉常用标题及强调标记。右键便签设置提醒，例如 `30 10` 表示半小时后提醒，此后每十分钟一次。提醒需要程序在运行。
- 监控组件读取系统 CPU、内存、磁盘、网络、电池及单个 GPU 引擎的峰值。不可用的计数器显示横线。
- 规则插件是 plugins 目录下的 UTF-8 文本文件，扩展名为 .rules，语法同上。刷新后读取，排在自定义规则之后。没有加载外部可执行代码。
- Pro 正在运行时可执行以下命令。主题编号 1 到 5 按设置中心排列。

```powershell
.\RustFrames-Pro.exe show
.\RustFrames-Pro.exe hide
.\RustFrames-Pro.exe refresh
.\RustFrames-Pro.exe search
.\RustFrames-Pro.exe theme 2
.\RustFrames-Pro.exe profile "工作"
```

## 数据和边界

配置保存在程序旁的 RustFrames-Lite.data 或 RustFrames-Pro.data。按日保存旧配置，保留约 14 天，手动备份及撤销记录另存。**备份仅覆盖配置，不备份用户文件**。配置可能包含本地路径、便签和启动参数，请勿公开。升级前退出应用，保留数据目录。

当前是功能测试版。采用桌面底层工具窗口，监听 Explorer 重启和显示变化。玻璃主题使用透明度和绘制高光模拟，未实现实时光学折射。便签只提供基础预览。未承诺覆盖所有游戏平台、商店应用或上游全部插件。多屏混合 DPI、Win+D、长时间稳定性和不同显卡驱动仍需实机验证。发布包暂未签名。

## 构建

使用 Rust stable MSVC、Visual Studio C++ 工具和 Windows SDK。

```powershell
cargo test --locked
cargo test --locked --features pro
cargo build --locked --release
cargo build --locked --release --features pro
```

本机构建使用相同输出文件名 target/release/rustframes.exe。Actions 分开编译、运行窗口测试并将两个版本重命名打包。

## 来源与许可

开发参考 [DesktopFramesPlus f2211ce](https://github.com/limbo666/DesktopFramesPlus/tree/f2211ce6f0733b537b7e8618be16287c00d74a72)。RustFrames 使用 [MIT 许可](LICENSE)。感谢 Nikos Georgousis 和 BirdyFences 原作者 HakanKokcu。仓库及分发包保留 [DesktopFramesPlus 许可](licenses/DesktopFramesPlus-MIT.txt) 和 [BirdyFences 许可](licenses/BirdyFences-MIT.txt)。
