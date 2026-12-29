# DePet 0.1.0 本地发布验收

本机验证日期为 2026-12-29，目标平台为 Windows 11 x64。应用二进制对应 Git 提交 `840d180` 后的程序源码。下表的实机结论只适用于本次测试环境。

## 交付物

| 项目 | 内容 |
| --- | --- |
| ZIP | `dist/DePet-0.1.0-windows-x64.zip`，5,715,804 字节 |
| ZIP SHA-256 | `6976f49cc816a2e9a49d26c1e616d894f44ecd1fcb3034b7dfef2084d58d4edc` |
| 程序 SHA-256 | `9533ead147f4a3d31a1a5acc0d72de295deb64327ccf281fd8a3c1d0d2643252` |
| 内容 | DePet.exe、中文使用说明、依赖声明、Rust 标准库声明、逐文件校验清单 |
| 来源 | 原创几何黑猫与图标，内置 OpenAI Sound 生成的两段本地音效。未使用 Cat Cursor 的代码或 Midnight 素材 |
| 发布范围 | 本地未签名构建。没有提交到远端、上传发行版或修改真实登录启动项 |

脚本对原始 ZIP 与解压目录分别校验。重新编译或打包后文件时间戳等信息可能变化，应使用当次生成的校验文件。

## 环境

- 系统为 Windows 11 专业版 10.0.26300，非提升权限。CPU 为 AMD Ryzen 7 8845HS，16 个逻辑处理器。GPU 为 Radeon 780M，驱动 32.0.21030.2001。平衡电源计划。
- 一块活动屏幕，3840 × 2160、60 Hz、192 DPI，系统缩放 200%。默认猫窗大小为 360 × 360 个物理像素，其中透明部分不接收点击。
- Rust 与 Cargo 1.101.0、GPUI 0.3.0、MSVC x64、PowerShell 7.6.9。便携版使用 [静态运行库配置](../scripts/portable.toml)，用 dumpbin 核对过 EXE 导入表，没有直接依赖 VCRUNTIME140.dll。

## 验证结果

| 覆盖面 | 实测或检查方法 | 结果 |
| --- | --- | --- |
| 构建与核心状态 | 格式检查、Clippy 严格模式、普通与静态运行库 Release 测试 | 30 项 Rust 测试通过，覆盖固定步长、碰撞、长帧、切换模式、姿态、屏幕、存储、单实例和系统事件 |
| 陪伴模式 | 24 组随机种子，分别推进启动与召回后的 150 秒 | 安静观察时不会走离落点，玩球后返回，拖动可更新落点 |
| 动态轮廓 | 60 秒检查中心、角落和同一尾尖像素 | 尾尖 411 次命中、822 次穿透，GDI 句柄起止均为 52。中心持续命中，角落透过 |
| 边缘误差 | 深浅纯色测试背景，每个背景测试 180、225、270、360 像素方窗，每个组合 10 帧 | 对比 80 次绘制和命中快照，共 2,076,034 个命中像素。双向检查未发现超过 2 个物理像素的差异 |
| 实际鼠标输入 | 脚本创建独立文本编辑框，校验按下、移动、窗口外松开、抓取毛线球、抚摸及双击 | 编辑框前台、键盘焦点和插入点保持，重力落地、跳跃、抚摸、抛接球和归位通过 |
| 穿透与菜单 | 测试编辑框接收穿透点击，作用于真实原生菜单。按 Shell v4 格式向本次测试窗口派发托盘回调 | 10 轮隐藏与恢复通过，手动隐藏跨全屏保持，设置可单独关闭，退出码为 0，图标已移除 |
| 全屏与会话 | 10 次真实无边框前台窗口进出全屏，另向测试 HWND 投递 TaskbarCreated、锁屏、解锁、挂起、恢复通知 | 短于防抖窗口的切换没有触发隐藏。10 次全屏进出和图标注册检查通过，托盘召回能覆盖本次全屏避让 |
| 设置 | GPUI 控件点击及定向键盘消息，切换全部模式，调整大小、透明度、置顶、活跃度、音量、自动休息、全屏开关 | Tab、回车、Esc、完成按钮、关闭后重开、重复启动召回、末次修改立即退出、静止位置重启通过 |
| 启动项与快捷键 | 独立的易失注册表测试项。短暂注册同一快捷键制造冲突，随后释放并向测试程序发送 WM_HOTKEY | 新增、幂等写入、移除和同名保护通过。快捷键冲突提示、注册、召回和注销通过 |
| 音效 | 检查嵌入的 PCM 头、静音样本和非零样本，验证合成音振幅与 WinMM 静音播放路径 | 默认不开声音，隐藏和勿扰会停止音效，未改系统音量 |
| 便携运行 | 从带中文和空格的目录启动解压版。用独立 LOCALAPPDATA，子进程 PATH 只保留 Windows 与 System32 | 首次启动和默认配置、图标、设置保存、重启与退出通过，解压目录未新增或修改文件 |
| 独立验收脚本 | 使用 Windows PowerShell 5.1，单独复制测试脚本、Win32 绑定和 ZIP，移除测试进程 PATH 中的开发工具 | 无需 Cargo 即可核验并启动。传入错误校验值时在解压前拒绝执行 |
| 配置容错 | 写入旧版本、损坏、超大、被独占及更高版本的测试配置 | 旧配置补齐默认值，损坏文件保留备份。无法安全覆盖的文件保持原样 |

轮廓测试只在同一台机器上调整独立探针窗口尺寸。每次截取前后都会检查原生区域是否相同，跳过跨帧的样本。以测试底色与像素之间任一 RGB 通道相差至少 6 为可见条件，计算命中区域与可见像素的双向邻域。该结果不能排除短于采样周期的闪动。首屏实机记录见 [浅色](intro-light.gif) 和 [深色](intro-dark.gif)，每段 91 帧、20 FPS，录制频率独立于程序绘制频率。

## 性能与持续运行

正式采样使用上面校验值相同的解压版二进制副本。测试驱动通过模拟目标喂给实际行为机，仍使用 GPUI 窗口、实际 GDI 区域、位置更新和绘制路径。测试窗口在底层、整窗穿透，禁用托盘、自启动、声音与真实光标读取。系统中其他工作负载可能影响结果。

预热 60 秒，每个场景再采样 300 秒。CPU 为进程时间增量除以墙钟时长及 16 个逻辑处理器。私有工作集使用 Windows 进程内存计数器，按 MiB 换算。每 5 秒读取一次资源占用。帧间隔在 GPUI 的桌宠渲染回调入口计时，P95 为排序后的第 95 百分位，含慢帧。它反映应用提交绘制的节奏，不保证显示器逐帧呈现。

### 分场景结果

2026-12-29 04:22 至 04:52 UTC，五个场景依次运行。每个场景重新启动一个进程，采集 61 个资源读数。此时另一个隔离实例在做持续运行测试。两组测试的进程计数独立，使用同一台机器的 CPU、GPU 和桌面合成器。

| 场景 | 平均 CPU | 私有工作集峰值（MiB） | GDI 对象数 | 平均 FPS | 帧间隔 P50（ms） | 帧间隔 P95（ms） |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 待机 | 0.2774% | 19.773 | 49 | 15.57 | 67.146 | 84.416 |
| 散步 | 0.6097% | 20.719 | 49～51 | 30.00 | 33.329 | 49.814 |
| 跑动 | 1.0221% | 21.727 | 49～51 | 60.00 | 16.664 | 18.313 |
| 玩球 | 1.1591% | 22.156 | 49～51 | 59.99 | 16.665 | 18.592 |
| 睡眠 | 0.1572% | 11.062 | 49 | 4.83 | 201.091 | 217.735 |

三项指标均达到本机目标。待机 CPU 低于 1%，各场景私有工作集低于 100 MiB，跑动和玩球的帧间隔 P95 均在 20 ms 以内。跑动的 17,999 个帧间隔中有 15 个超过 20 ms，最长 20.716 ms。玩球的 17,995 个帧间隔中有 75 个超过 20 ms，最长 35.157 ms。待机时坐姿约为 15 FPS，伸展和短暂姿态过渡会提高平均值。散步目标为 30 FPS，睡眠约每 200 ms 更新一次。

[分场景摘要](measurements/scenes.json)包含程序校验值、时段、资源和帧间隔分位数。[原始资源读数](measurements/scenes.csv)中的 `Elapsed` 和 `CpuSeconds` 以秒计，`PrivateWS`、`WS` 和 `PrivateBytes` 依次是私有工作集、总工作集和私有提交量，单位均为 MiB。

### 持续运行

混合场景每 120 秒轮换待机、散步、跑动、玩球和睡眠，每 60 秒检查一次进程资源。8 小时记录正在采样。逐帧原始记录在本机的 `target/release-scenes` 和 `target/release-soak`，均为构建产物。

## 复测

在仓库根目录的 PowerShell 7 中运行。便携打包前需安装 rust-docs。为便于核对哈希，建议在当前副本测试结束后再重新打包。

~~~powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo --config scripts/portable.toml test --release --locked --target x86_64-pc-windows-msvc
pwsh -NoProfile -File scripts/package.ps1
pwsh -NoProfile -File scripts/test-package.ps1 -AllowWindow
$exe = 'dist/DePet-0.1.0-windows-x64/DePet.exe'
pwsh -NoProfile -File scripts/probe.ps1 -Executable $exe -Seconds 60
pwsh -NoProfile -File scripts/contour.ps1 -Executable $exe -AllowWindow
pwsh -NoProfile -File scripts/preferences.ps1 -Executable $exe -TestShortcut
pwsh -NoProfile -File scripts/visibility.ps1 -Executable $exe -AllowWindow -Cycles 10
~~~

**以下两条命令会移动鼠标，向测试窗口发送真实鼠标输入。** 只在已解锁且空闲的桌面运行，测试期间不要操作键鼠。第一次使用 P0b 探针，第二次使用实际桌宠。运行 `-TestShortcut` 的设置测试也需让出 Ctrl + Alt + Shift + D。

~~~powershell
pwsh -NoProfile -File scripts/interaction.ps1 -Executable $exe -AllowMouse
pwsh -NoProfile -File scripts/interaction.ps1 -Executable $exe -AllowMouse -Live -Cycles 10
~~~

性能测试在每次运行时使用独立目录，输出主机信息、按帧记录、进程读数与 JSON 摘要。

~~~powershell
pwsh -NoProfile -File scripts/performance.ps1 -Executable $exe
pwsh -NoProfile -File scripts/performance.ps1 -Executable $exe -Scenario mixed -Warmup 60 -Seconds 28800 -Interval 60
~~~

### 在没有 Rust 开发环境的机器上验收

把原名 ZIP、[test-package.ps1](../scripts/test-package.ps1) 和 [PetInput.cs](../scripts/PetInput.cs) 放进同一个文件夹。从可信的验收记录取对应版本的 ZIP 校验值，在该目录的 PowerShell 中运行。下面的哈希只适用于本次生成的 ZIP。

~~~powershell
$sha = '6976f49cc816a2e9a49d26c1e616d894f44ecd1fcb3034b7dfef2084d58d4edc'
.\test-package.ps1 -Archive .\DePet-0.1.0-windows-x64.zip -ExpectedSha256 $sha -AllowWindow
~~~

独立模式支持 Windows PowerShell 5.1 或 PowerShell 7。省略 `-AllowWindow` 可只验证文件和版本。加上此参数会在临时目录中解压、使用独立的用户配置启动桌宠，检查前台窗口、托盘、首次设置、退出和解压目录完整性。请在空闲且未全屏的桌面运行。按本机策略执行受信任的本地脚本。本次 5.1 测试只对测试子进程使用了 RemoteSigned，未修改用户或系统的执行策略。

## 仍需独立环境复核

- 只有一块活动显示器。100%、125%、150%、200% 的坐标转换、负坐标、竖屏、任务栏四边和拔屏回退已用模拟布局验证。真实多屏跨 DPI 拖拽、热插拔和其他显卡仍需对应设备。
- 没有锁定用户会话、重启 Explorer 或重启设备。系统消息路径已验证，重启后的真实登录启动还需在隔离设备上确认。
- 本机无可用的干净 Windows 虚拟机。最小 PATH 和独立配置目录测试不能证明全新系统镜像中的运行库、字体和驱动一定齐备。
- 已确认沿用原创黑猫。当前为本地候选版，对外发布前仍需安排签名与依赖许可复核，特别是 [SeaHash 的声明来源](../packaging/licenses/README.md)。
