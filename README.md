# DePet · 3D 桌面黑猫

DePet 是一只住在 Windows 11 桌面上的 3D 黑猫。它会散步、注视鼠标、追毛线球，累了就趴下来睡觉。程序使用 Rust、GPUI、Direct3D 11 和 Win32，离线运行，默认静音。

<img src="docs/turn.gif" width="400" alt="从正面绕到背面再回到正面的三维黑猫">
<img src="docs/appearance.png" width="295" alt="外观设置和 3D 视角控制">

左图由应用的三维渲染器生成。运行时，小猫周围的桌面透明，视角可自由旋转。另见 [互动设置](docs/interaction.png) 和 [系统设置](docs/system.png)。

## 开始使用

本地便携版位于 `dist/DePet-0.2.0-windows-x64.zip`。解压整个文件夹后双击 **DePet.exe**。可直接运行，无需管理员权限。此版本未签名，未对外发布。克隆源码后可按下方命令自行生成 ZIP。

- **旋转视角**时，按住 Shift，用鼠标左键在猫身上左右拖动。松开后保持角度，Shift + 单击回正。右键选择「转一圈」会自动展示一周，再回到起始视角。
- **找不到猫**时，再次双击程序，猫会回到鼠标所在屏幕。通知区的猫脸可能在隐藏图标区。
- **不想被打扰**时，右键猫身，选择「鼠标穿透」或「活动模式 → 勿扰」。单击托盘猫脸即可恢复交互。
- **调整设置**时，右键猫身或猫脸，选择「偏好设置」。设置窗口支持 Tab、Shift + Tab、回车、空格和 Esc。
- **退出**时，右键猫身或托盘图标，选择「退出 DePet」。关闭设置页会保留桌宠。

## 和小黑猫玩一会儿

| 操作 | 小猫的反应 |
| --- | --- |
| 鼠标靠近 | 眼睛先看过来，头部随后转动 |
| 单击或双击 | 单击眯眼回应或唤醒，双击原地跳跃 |
| 在猫身上来回抚摸 | 眯眼、冒爱心，开启音效后会呼噜 |
| 按住左键移动 | 抓住猫跨屏拖动，松手后下落，快速甩动可抛出 |
| 右键选择「睡一会儿」 | 主动休息，直到明确叫醒 |
| 右键选择「打个滚」 | 原地翻滚后恢复 |
| 右键选择「抛毛线球」 | 追逐、拍打毛线球。单击球、拖拽抛出都能继续玩，右键球可收起 |

猫身和毛线球的可点击区域会随动作及视角变化。脚底阴影、爱心和睡眠符号始终穿透。普通点击与拖拽不改变当前编辑器的键盘焦点。

## 活动模式与设置

| 模式 | 行为 |
| --- | --- |
| 自由 | 随机散步、伸展、观察、坐卧，安静一段时间后休息 |
| 跟随 | 在当前屏幕底边与鼠标保持约 90 个桌宠单位的水平间距，拖动后暂停跟随 3 秒 |
| 陪伴 | 留在落点。玩球后返回原位，拖动可重选落点 |
| 勿扰 | 趴睡、静音、鼠标穿透，单击托盘图标可恢复上一模式 |

可调整大小（50%～300%）、不透明度（30%～100%）、活跃度、自动休息时间、音量、置顶和全屏避让。全屏避让只针对猫所在的显示器，手动隐藏会一直保留到你主动恢复。登录启动与全局召回键 **Ctrl + Alt + Shift + D** 均需在「系统」页主动开启。

设置保存在 `%LOCALAPPDATA%\DePet\settings.json`。只保存偏好和脚底位置。拖动时用短时内存样本估算抛掷速度，释放时清空。应用不记录鼠标轨迹、键盘输入或其他窗口的标题与内容。损坏的 JSON 会保留为 `settings.broken-时间戳.json`。遇到高版本或不可读取的配置时保留原文件。

如要移动或删除程序，先在原位置关闭已启用的「开机启动」，再退出并移动或删除解压目录。要重置偏好，退出后将配置文件改名留作备份。

## 从源码构建

开发环境为 Windows 11 x64、Rust stable MSVC、Visual Studio C++ Build Tools、Windows SDK 和 PowerShell 7。使用项目锁定的 GPUI 0.3.0。首次构建需下载 Cargo 依赖，便携打包还需工具链自带的 `rust-docs` 组件。

~~~powershell
cargo run --locked --release
~~~

可向程序传入 `--settings` 直接打开设置。若显示驱动有兼容问题，可以先退出程序，再加上 `--software-3d` 启动。Windows WARP 会接管模型渲染，仍保留三维光照和遮挡，可能增加 CPU 占用。用 `--data-dir` 指向独立目录可隔离测试配置。同一登录会话、同一配置目录只运行一个实例。

~~~powershell
pwsh -NoProfile -File scripts/package.ps1
~~~

打包脚本使用静态 MSVC 运行库配置，在 `dist` 生成可执行目录、ZIP 和独立的 SHA-256 校验文件。ZIP 内含中文说明、逐文件校验值、Rust 标准库与其他依赖声明。已缓存全部依赖时可给打包脚本加 `-Offline`。

## 三维角色与实现

- [实施方案](docs/plan.md) · [便携包说明](docs/release.md)
- [行为和模式](src/behavior.rs) · [物理运动](src/physics.rs) · [动画姿态](src/rig.rs) · [旋转控制](src/orbit.rs)
- [三维造型](src/model/kitten.rs) · [网格](src/model/mesh.rs) · [材质与光照](src/model/lighting.hlsl) · [Direct3D 11 渲染](src/model/gpu.rs)
- [窗口与合成](src/desktop.rs) · [动态命中区域](src/mask.rs) · [接触阴影](src/shadow.rs) · [Win32 交互](src/native.rs)
- [全屏避让](src/visibility.rs) · [托盘](src/tray.rs) · [偏好设置](src/preferences.rs) · [配置保存](src/persist.rs)

运行 `cargo run --release --locked --example studio -- target/studio --turn`，可用同一模型导出 360° 预览、不同角度的动作图和多尺寸图标。运行桌宠时无需这些预览文件。

当前版本使用 DePet 原创黑猫，保留金色眼睛、月牙胸斑和浅色轮廓。参考 [Cat Cursor](https://github.com/brocketdesign/cat-cursor) 的交互与三维渲染思路。包内未包含其 Midnight 角色及实现。猫叫和呼噜由 OpenAI Sound 生成，以本地 PCM 音效嵌入程序。[第三方声明来源](packaging/licenses/README.md)记录了需要单独补充许可文本的依赖。
