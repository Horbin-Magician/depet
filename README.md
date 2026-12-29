# DePet

Windows 11 x64 桌宠，使用 Rust、GPUI 0.3.0 和 Win32。当前版本完成了 P0b 的动态轮廓、拖拽、系统托盘和焦点验证。

![P0b 实机录制的测试猫在呼吸、眨眼和摆尾](docs/p0b.gif)

上图是 Release 版在纯色测试窗口前的录屏。运行时背景透明。角色是原创几何测试猫，未使用 Cat Cursor 的 Midnight 素材。当前松手后停在放置位置，重力、落地和自主行走属于 P1。

## 运行

开发环境采用 Rust stable MSVC x64、Visual Studio C++ Build Tools 和 Windows SDK。首次构建需要下载 Cargo 依赖。

~~~powershell
cargo run --locked --release
~~~

编译后可直接双击 `target/release/depet.exe`。桌宠出现在主屏工作区中央。Windows 可能把猫脸图标放在任务栏的隐藏图标区。

| 操作 | 效果 |
| --- | --- |
| 左键单击猫身 | 切换琥珀色和薄荷色眼睛 |
| 按住左键移动超过 4 个逻辑像素 | 抓起并拖动，松开后停在当前工作区内 |
| 右键猫身或托盘图标 | 显示或隐藏桌宠、切换鼠标穿透、召回到当前屏幕、退出 |
| 单击托盘图标 | 显示桌宠并恢复交互，保留位置 |

普通模式下只有猫的轮廓接收点击。开启「鼠标穿透」后整只猫仍可见，点击会落到下方应用。找不到猫时，右键托盘图标并选择「召回到当前屏幕」。

## 验证

~~~powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
pwsh -File ./scripts/probe.ps1 -Profile release
~~~

窗口检查会依次启动原生透明和轮廓裁剪两种模式，采样中心、角落和摆动的尾巴，不发送输入。加上 `-Seconds 60` 可延长采样。调试版本用 `-Profile debug`。

**以下测试会移动鼠标并发送真实鼠标输入。** 在已解锁且空闲的 Windows 桌面上运行，测试期间请勿操作鼠标。脚本创建独立编辑框，检查前台窗口、插入点、动画、拖拽、穿透、菜单和退出，结束后恢复指针位置。若前台或点击目标意外改变，测试会中止。

~~~powershell
pwsh -File ./scripts/interaction.ps1 -Profile release -AllowMouse
~~~

详情见 [P0b 验收记录](docs/p0b.md) 和 [实施方案](docs/plan.md)。
