# RustFrames

**RustFrames 是基于 [limbo666/DesktopFramesPlus](https://github.com/limbo666/DesktopFramesPlus) 进行二次开发和 Rust 移植的 Windows 桌面整理项目。** 由 MOSSDATA-NETWORK 独立维护，采用 Rust、Win32 和 Direct2D。

RustFrames is an independent Rust port and further development of [DesktopFramesPlus](https://github.com/limbo666/DesktopFramesPlus) by Nikos Georgousis (LIMBO666).

## 当前进度

首个原型在普通 Win32 窗口中用 Direct2D 绘制 12 个占位图块。拖动窗口边缘可观察列数变化。窗口通过系统消息按需重绘，不读取或更改桌面文件。Lite 和 Pro 暂时共用同一个渲染测试，窗口标题标明构建版本。

### 在 Windows x64 上运行

需要稳定版 Rust MSVC 工具链、Visual Studio C++ 构建工具和 Windows SDK。

```powershell
cargo test
cargo run --release
cargo run --release --features pro
```

## 开发路线

1. **原型验证**。测试桌面挂载、真实图标、Win+D、Explorer 重启恢复及不同 DPI 下的渲染，记录工作集和空闲 CPU。
2. **Lite**。实现分区、文件夹映射、拖放、标签页、分类预览及撤销。默认虚拟归类，分别识别文件夹、游戏本体、游戏平台、办公软件和文档。保留游戏与软件安装路径。
3. **Pro**。在共享核心上增加多套布局、自动切换、便签、监控组件和命令行控制。

两个版本均计划提供 Fluent、极简玻璃、液态玻璃、模块卡片和隐形桌面五种可切换预设。以上功能仍在规划中。

## 来源与许可

移植参考 [DesktopFramesPlus 的 f2211ce 版本](https://github.com/limbo666/DesktopFramesPlus/tree/f2211ce6f0733b537b7e8618be16287c00d74a72)。初版渲染探针为 Rust 新写代码，尚未移植上游完整功能。

RustFrames 使用 [MIT 许可](LICENSE)。感谢 Nikos Georgousis 和原始 BirdyFences 作者 HakanKokcu。仓库保留 [DesktopFramesPlus 许可原文](licenses/DesktopFramesPlus-MIT.txt) 和 [BirdyFences 许可原文](licenses/BirdyFences-MIT.txt)。
