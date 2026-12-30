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

西高地白梗延续项目的第 5 版参考图。立耳、深色眼缘、黑鼻、向外生长的腮毛和根粗尖细的直尾参考[美国西高地白梗俱乐部的犬种标准](https://westieclubamerica.com/about-westies/Official-Standard-West-Highland-White-Terrier.pdf)。角色由程序构建，未嵌入外部照片。`westie.rs` 构造毛束、耳朵、口鼻、四肢和尾巴。`westie.hlsl` 绘制毛流、内耳、带高光的深棕眼睛、随张口幅度变化的舌头和爪垫。点击判定与着色器使用相同的曲面深度计算。

`src/pose/canine.rs` 为西高地计算步态、抬爪、摇尾、侧翻、呼吸和玩球等姿态。`src/behavior/canine.rs` 负责编排动作、取球与发声时间。犬吠、哼唧、轻喘、嗅闻、刨地和抖毛等音效由 OpenAI Sound 生成，在本地剪辑、调整电平并转换为 24 kHz 单声道 PCM。

`build.rs` 将 `westie.hlsl` 和 `yarn.hlsl` 引入 `cat.hlsl`，让 Windows 和 macOS 使用同一份角色着色代码。自由滚动和叼在嘴里的毛线球使用相同的纹理、光照和转角。macOS 构建结合 `src/macos/shaders.metal` 的 Metal 入口生成内嵌源码。气泡和动作线由 Windows GDI+ 或 macOS Core Graphics 绘制，独立于鼠标命中区域。

源目录仅用于读取。打包后的程序可离线运行，运行时不加载外部 C# 项目。所提供的版本未附明确的授权文件，当前交付仅在本地使用，未对外发布。
