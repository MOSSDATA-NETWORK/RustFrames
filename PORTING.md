# DesktopFramesPlus 移植对照

依据 [上游 f2211ce 源码](https://github.com/limbo666/DesktopFramesPlus/tree/f2211ce6f0733b537b7e8618be16287c00d74a72/Code/Desktop%20Frames) 和 [使用手册](https://github.com/limbo666/DesktopFramesPlus/blob/f2211ce6f0733b537b7e8618be16287c00d74a72/desktop_frames_simple_manual.md)。Windows 版采用 Rust、Win32 和 Direct2D，选项使用原生控件、GDI 和 GDI+。

| 上游入口 | Rust 对应实现 | 当前范围和差异 |
|---|---|---|
| OptionsFormManager、Search、Save | src/options.rs、src/ui.rs | 系统、浅色和深色外观，十分类、搜索、应用、保存、取消。搜索定位到页面，未逐控件高亮。界面目前为中文 |
| TrayManager、FrameManager.StartupData | src/main.rs、src/actions.rs | 托盘、选项、单实例、按需建框。按用户要求不自动创建起始框 |
| DesktopIconManager | src/shell.rs | Progman / WorkerW 图标列表、可选圆点、退出与异常恢复。真实资源管理器重启和多显示器切换需单独验证 |
| DesktopFrameDraw、TitleEditing | src/drawing.rs、src/desktop.rs | 可选 Ctrl + Shift 拖动，Ctrl 单击标题，命名对话框。手势采用定时采样，仍可能与系统框选冲突 |
| FrameManager.Tabs、Layouts | src/model.rs、src/actions.rs、src/options.rs | 手动标签、显示器布局、命名快照、快捷键。未复现所有停靠与标题特效 |
| AutoOrganizeManager、OrganizerRuleStore | src/classify.rs、src/organizer.rs、src/moves.rs | 规则、预览、导入条件、同盘移动与逐项撤销。导入不启用磁盘操作。冲突跳过，不覆盖同名目标。文件夹、游戏及办公识别为扩展 |
| PortalFrameManager | src/desktop.rs、src/main.rs | 目录映射、导航、筛选、排序。详细列、回收站和资源管理器完整拖放未移植 |
| NoteFrameManager、Plugins | src/markdown.rs、src/widgets.rs、src/pro.rs | Pro 支持便签、提醒与内置及声明式组件。未加载原版 .NET 插件、脚本和任意命令 |
| Profiles、Integration、Tools | src/pro.rs、src/import.rs、src/model.rs | Pro 工作空间、CLI 子集，双版本备份与部分导入。未覆盖原版全部 CLI、语言包、在线更新、诊断日志和多实例配置 |

仅使用隔离场景测试图标显示切换及真实移动。对用户实际桌面仅进行只读核对。
