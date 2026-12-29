# DePet 1.0.0 · Windows 11 x64 交付记录

**启动**　完整解压 `dist/DePet-1.0.0-windows-x64.zip`，双击文件夹内的 **DePet.exe**。角色、着色器、图标和本地音效已嵌入程序。无需安装、管理员权限、网络或 .NET。此构建未签名，仅在本机交付。

**升级**　如果开启了登录启动，先在旧程序中关闭该选项。从托盘退出旧版后，可将 `%LOCALAPPDATA%\DePet` 整个复制留存。1.0.0 可读旧设置，保存时升级到格式 2。新旧版使用同一目录时请避免轮流写入。需要试用或回退时，可用 `--data-dir` 指定单独的目录。

**找回与恢复**　再次启动程序可召回小猫。托盘菜单可以打开设置和退出程序。图形驱动不兼容时，完全退出后试用 `DePet.exe --software-3d`。自动备份只保留偏好。要完整保留陪伴统计，请另外备份主文件。损坏的主文件会作为 `settings.broken-*.json` 隔离。

[操作说明](../README.md) · [动作演示](play.gif) · [技术方案](plan.md)

## 本次构建

| 文件 | 大小 | SHA-256 |
| --- | ---: | --- |
| `DePet-1.0.0-windows-x64.zip` | 5,856,415 字节 | `6897e416821c2931d080f4db8381a8ac093b12f7a17b4886f4e123a23cfc28b1` |
| `DePet.exe` | 14,060,032 字节 | `c7e0d177b3b211bc045a4d6fe0766a882b4858b55d699cd228a102095c0a3872` |

ZIP 旁的 `.zip.sha256` 对应整包。包内另有中文说明 `README.zh-CN.txt`、第三方声明 `THIRD_PARTY_NOTICES.txt`、Rust 标准库声明 `RUST-NOTICES.html` 和文件清单 `SHA256SUMS.txt`。重新打包后需使用新生成的摘要。

可执行文件使用静态 MSVC 运行库，文件版本与产品版本均为 1.0.0。打包脚本已核对目标平台 267 个依赖包和 161 份去重声明文本。Midnight 模型与着色器取自项目提供的 Cat Cursor 源码，本地副本没有附明确许可文件。参见[来源记录](../src/model/SOURCE.md)和[依赖说明](../packaging/licenses/README.md)。未将构建上传或公开发布。

## 版本变化

| 版本 | 主要变化 |
| --- | --- |
| 0.4.0 | 增加洗脸、翻肚皮、歪头、追尾巴、扑空和入睡前的动作 |
| 0.5.0 | 区分八个触碰部位。小猫会注视移动中的毛线球、伸爪够球、蓄力扑球和自动收球 |
| 0.6.0 | 增加窗口探索、跨屏移动和屏幕边缘探头。落在窗沿后会随窗口移动，支撑消失后落下 |
| 0.7.0 | 增加智能避让、定时勿扰、活动边界和禁入带 |
| 0.8.0 | 增加每日问候、陪伴时长、互动偏好、夜间作息和记忆管理 |
| 0.9.0 | 增加专注、休息、倒计时和喝水、久坐、护眼提醒 |
| 1.0.0 | 对齐脚底与工作区底边，减少重复绘制，支持自动节能、旧版偏好迁移和损坏恢复 |

## 本地打包

在项目根目录使用 PowerShell 7 运行 `pwsh -NoProfile -File scripts/package.ps1`。依赖已缓存时可加 `-Offline`。脚本将便携目录、ZIP 和校验文件写入 `dist`。

在 PowerShell 中执行以下命令可核对压缩包与同目录下的校验文件。返回 `True` 表示两者一致。

~~~powershell
$zip = 'dist/DePet-1.0.0-windows-x64.zip'
$expected = (Get-Content -LiteralPath "$zip.sha256" -Raw).Split(' ')[0]
(Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -eq $expected
~~~
