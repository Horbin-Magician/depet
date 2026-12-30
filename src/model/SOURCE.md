# 角色来源

本目录的 `cat.hlsl` 来自用户提供的 Cat Cursor 源码，作者为 [brocketdesign](https://github.com/brocketdesign/cat-cursor)，本地副本的提交为 `320436985a25f86e9e4518ab54f4dce4d7f83117`。以 Windows 版本作为基准。

| 原文件 | 在 DePet 中的用途 |
| --- | --- |
| [cat.hlsl](https://github.com/brocketdesign/cat-cursor/blob/320436985a25f86e9e4518ab54f4dce4d7f83117/windows/cat.hlsl) | 保留原有 Midnight 着色，并分派西高地的绘制。两组常量缓冲区与着色器布局对应。构建时另编译调用原有 `shade` 的单次采样入口，供 WARP 节能使用 |
| Style.cs、Rig.cs、Maths.cs | 默认角色颜色、体型、关节构造、头部坐标系与投影 |
| Pose.cs、Follower.cs | 关节目标、弹簧、转向、动作节奏和表情，适配桌宠行为机 |
| Renderer.cs、Still.cs、Studio.cs | 着色器入口、头像与缩略图的取景方式 |
| Effects.cs、Languages/zh-Hans.json | 喵叫气泡、爱心、睡眠和拍击标记 |
| promo/main.swift | 角色海报中 Midnight 的站姿、时间点和方向 |

西高地白梗按第 5 版参考图设计，沿用现有的动作骨架。`westie.rs` 构建立耳、额前翘毛、两侧腮毛、分瓣的下巴、前伸的口鼻和短尾，调整站姿和抬爪动作。`westie.hlsl` 处理白毛、耳廓、金色眼圈和爪尖，在口鼻表面绘制鼻梁、笑脸与舌头。点击判定和着色器使用相同的曲面深度计算，两侧下垂的毛束都属于下巴。

`build.rs` 将 `westie.hlsl` 引入 `cat.hlsl`，让 Windows 和 macOS 使用同一份角色着色代码。macOS 构建提取角色着色和 `lighting.hlsl` 中的毛线纹理函数，结合 `src/macos/shaders.metal` 的 Metal 入口生成内嵌源码。毛线球用解析球面投影。角色、偏好设置头像和程序图标共用投影数据。气泡和反应标记由 Core Graphics 绘制。

源目录仅用于读取。打包后的程序可离线运行，运行时不加载外部 C# 项目。所提供的版本未附明确的授权文件，当前交付仅在本地使用，未对外发布。
