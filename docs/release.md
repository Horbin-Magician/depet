# DePet 0.3.0 · Midnight

本地便携版面向 Windows 11 x64。可直接运行 `dist/DePet-0.3.0-windows-x64/DePet.exe`，也可将 `dist/DePet-0.3.0-windows-x64.zip` 整体解压后运行。程序无需管理员权限，使用静态 MSVC 运行库。此构建未签名，未对外发布。

## 角色与操作

本版接入本地提供的 Cat Cursor 默认黑猫 Midnight。使用原版 Windows 着色器与移植到 Rust 的空间骨架，保留 DePet 的独立桌面窗口、活动模式、拖拽、毛线球和托盘操作。角色在运行时实时绘制，安装目录无需外置模型、C# 源文件或 .NET。

- 右键猫身或托盘图标，选择「转一圈」。
- 按住 Shift 并用左键横拖可观察不同方向。Shift 单击回正。
- 设置页的 100% 为 Cat Cursor 默认尺寸。需要放大时调整「偏好设置 → 外观 → 桌宠大小」。
- 显示驱动不兼容时，可退出后运行 `DePet.exe --software-3d`，让 Windows WARP 渲染模型。

## 随包文件

| 文件 | 用途 |
| --- | --- |
| DePet.exe | 桌宠、角色、着色器、图标和本地音效 |
| README.zh-CN.txt | 互动、设置和卸载说明 |
| THIRD_PARTY_NOTICES.txt | Cat Cursor 来源和第三方依赖声明 |
| RUST-NOTICES.html | Rust 标准库声明 |
| SHA256SUMS.txt | 文件 SHA-256 清单 |

本次 ZIP 的 SHA-256 为 `f41b9d7e2e634369424cd5cf30f928a18dfbd37b8a1986bc3472b3ad248d066a`。再次打包后以当次生成的 `.zip.sha256` 为准。

本次只执行编译、资源生成和打包。未执行桌面交互测试、逐像素比对或持续运行测试。

[使用说明](../README.md) · [实现方案](plan.md) · [角色文件来源](../src/model/SOURCE.md) · [透明角色图](midnight.png) · [360° 预览](turn.gif)
