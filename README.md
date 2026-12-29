# DePet

Windows 桌宠，使用 Rust、GPUI 0.3.0 和 Win32。当前交付为[实施方案](docs/plan.md)和窗口验证程序。圆形双眼图案用于测试命中范围，尚未接入角色、动画或托盘。

## 复现窗口实验

在已解锁的 Windows 桌面上，使用 Rust stable MSVC x64、Visual Studio C++ Build Tools 和 Windows SDK。首次构建需要下载 Cargo 依赖。已缓存依赖时可加 --offline。

~~~powershell
cargo build --locked
./scripts/probe.ps1
~~~

脚本短暂打开两个测试窗口，以 WindowFromPoint 查询中心和左上角所属窗口，不发送点击。每轮只结束自己启动的程序。测试期间保持其他窗口不动。若桌面被远程锁定或有其他置顶窗口遮挡，结果可能失真。

~~~powershell
cargo run --locked
~~~

手动检查时，左键点击圆内切换眼睛颜色，右键点击圆内退出。若窗口未响应，可在运行终端按 Ctrl+C。运行 cargo run --locked -- --raw 可对照无裁剪版本。建议在记事本前方测试，分别检查圆外点击、圆内交互后键盘焦点、深浅背景边缘。测试版仅启动时计算一次区域。

## 项目文件

- [实施方案与验收标准](docs/plan.md)
- [窗口验证程序](src/main.rs)
- [双模式检测脚本](scripts/probe.ps1)
- [依赖版本](Cargo.toml)和 [Cargo 锁文件](Cargo.lock)
