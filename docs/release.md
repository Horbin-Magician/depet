# DePet 0.2.0 · Windows 11 x64

## 本地便携版

直接运行 `dist/DePet-0.2.0-windows-x64/DePet.exe`，也可以将 `dist/DePet-0.2.0-windows-x64.zip` 整体解压后运行。无需管理员权限。当前版本是本地未签名构建，未发布到远端。

| 文件 | 用途 |
| --- | --- |
| DePet.exe | 包含 Rust 桌宠、实时 3D 模型、着色器、图标与本地音效 |
| README.zh-CN.txt | 旋转、互动、隐藏、恢复与卸载说明 |
| THIRD_PARTY_NOTICES.txt | 第三方依赖声明 |
| RUST-NOTICES.html | Rust 标准库声明 |
| SHA256SUMS.txt | 同目录文件的 SHA-256 清单 |

本次 ZIP 为 5,789,556 字节，SHA-256 为 `87ad04115e2ac36b73604a9676140fb20ce8b05b03c8246aa4f2d314b22b0db1`。重打包后以新生成的 `.zip.sha256` 为准。

## 本版变化

- 黑猫、毛线球、爱心与睡眠标记由 Direct3D 11 实时绘制。当前使用 DePet 原创角色，未包含 Cat Cursor 的 Midnight 角色。
- 按住 Shift 并用左键横拖可观察侧面与背面。Shift 单击回正。右键猫身或托盘图标可选「转一圈」。
- 动态命中区域随模型姿态和视角变化。地面阴影随高度淡出，且始终穿透鼠标。
- 外观设置提供模型预览和视角控制。显示驱动不兼容时，可退出后运行 `DePet.exe --software-3d`，让 Windows WARP 渲染模型。

[操作和构建说明](../README.md) · [实现方案](plan.md) · [模型预览](turn.gif) · [依赖说明来源](../packaging/licenses/README.md)

本次便携包未另做发布验收与长时间运行测试。
