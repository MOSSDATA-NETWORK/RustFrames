# DesktopFramesPlus 移植对照

依据 [上游 f2211ce 源码](https://github.com/limbo666/DesktopFramesPlus/tree/f2211ce6f0733b537b7e8618be16287c00d74a72/Code/Desktop%20Frames) 和 [使用手册](https://github.com/limbo666/DesktopFramesPlus/blob/f2211ce6f0733b537b7e8618be16287c00d74a72/desktop_frames_simple_manual.md)。Windows 版采用 Rust、Win32 和 Direct2D，选项使用原生控件、GDI 和 GDI+。

| 上游入口 | Rust 对应实现 | 当前范围和差异 |
|---|---|---|
| OptionsFormManager、Search、Save | src/options.rs、src/ui.rs | 空闲淡化与隐藏、映射默认视图及水印、隐藏滚动条、系统、浅色和深色外观，十分类、搜索、应用、保存、取消。Enter 逐项查找并标记匹配按钮。提供英文设置和自定义 JSON 词典，提示与部分菜单仍为中文 |
| TrayManager、FrameManager.StartupData | src/main.rs、src/actions.rs | 托盘、选项、命名实例、按需建框。只使用手动建立或导入的分区，规则不得创建框 |
| DesktopIconManager | src/shell.rs | 按规则整理保留系统图标。手动隐藏独立确认，仅当前会话生效。Progman / WorkerW 图标列表、可选圆点、退出与异常恢复。真实资源管理器重启和多显示器切换需单独验证 |
| DesktopFrameDraw、TitleEditing | src/drawing.rs、src/desktop.rs | 可选 Ctrl + Shift 拖动，Ctrl 单击标题，命名对话框。手势采用定时采样，仍可能与系统框选冲突 |
| FrameManager.Tabs、Layouts | src/model.rs、src/actions.rs、src/options.rs | 手动标签、显示器布局、命名快照、快捷键。支持四边停靠、标题居中和项目计数，可调整各分区标题、边框、图标、间距及折叠策略，可切换、重排、重命名标签。未复现全部标题特效 |
| AutoOrganizeManager、OrganizerRuleStore | src/classify.rs、src/organizer.rs、src/moves.rs | 规则、预览、导入条件、同盘移动与逐项撤销。导入不启用磁盘操作。冲突跳过，不覆盖同名目标。文件夹、游戏及办公识别为扩展 |
| PortalFrameManager | src/desktop.rs、src/main.rs | 目录映射、导航、筛选、排序。详细列、回收站、真实路径的 Shell 拖入与拖出。已支持本地项目多选拖出，未覆盖虚拟 Shell 项目 |
| NoteFrameManager、Plugins | src/markdown.rs、src/widgets.rs、src/pro.rs | Pro 支持便签、提醒与内置及声明式组件。移植计算器、图片、IPv4、队列与音频峰值，终端使用独立命令提示符。识别七个内置 PluginId，导入轮播目录、显示方式、重扫和间隔。原版 WPF 插件接口、终端脚本和全部插件私有设置尚未兼容 |
| Profiles、Integration、Tools | src/pro.rs、src/import.rs、src/model.rs | Pro 工作空间、CLI 子集，双版本备份与部分导入。提供 JSON 查询、命名实例、日志和手动检查更新。Pro 已支持按实例版本检查 JSON 写入，包括便签、标签、项目引用、外观、工作空间及布局。尚未覆盖上游全部写命令和按对象的版本语义，不自动安装更新 |

仅使用隔离场景测试图标显示切换及真实移动。对用户实际桌面仅进行只读核对。
