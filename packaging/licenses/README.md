# 随包许可文本的来源

大多数文本由打包脚本直接读取当前 Cargo.lock 对应的本地 .crate。以下版本在发布到 crates.io 时省略了根许可文件。这里保留对应提交的 MIT 文本供离线打包，依赖版本更换后重新核对。

| 文件 | 上游版本 |
| --- | --- |
| accesskit.txt | [accesskit 0.24.1](https://github.com/AccessKit/accesskit/blob/a55d3e1a18bb9ef0e4bccc9083fb13c3e0ad8969/LICENSE-MIT) 及 [accesskit_consumer 0.38.0、accesskit_macos 0.26.3、accesskit_windows 0.34.0](https://github.com/AccessKit/accesskit/blob/c88605b96d04431f9c3c792464a0f2f253480e94/LICENSE-MIT) 共用相同文本 |
| lyon_path.txt | [lyon_path 1.0.19](https://github.com/nical/lyon/blob/56219c95c658d4f39de7b190d98e57d5773ba241/LICENSE-MIT) 与 [lyon_geom 1.0.20](https://github.com/nical/lyon/blob/db98d26a1a90076a7a894262dcb51117eef643c8/LICENSE-MIT) 共用相同文本 |
| profiling.txt | [profiling 及 profiling-procmacros 1.0.18](https://github.com/aclysma/profiling/blob/8271551172eb6fa4cba47369aedd93790c623df9/LICENSE-MIT) |
| objc2.txt | [objc2 0.5.3 项目 MIT 原文](https://github.com/madsmtm/objc2/blob/5237cbf081d04ef75a1f6a207b4018e7c1ae7438/LICENSE.txt)。同仓库的 objc2、block2、dispatch2 和框架绑定选择清单中的 MIT 选项，另列出每个包的作者。参见[上游说明](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md) |
| pathfinder.txt | pathfinder_geometry 0.5.1 和 pathfinder_simd 0.5.7 的 `src/lib.rs` 中的版权声明与标准 MIT 条款 |
| svg_fmt.txt | [svg_fmt 0.4.5](https://github.com/nical/rust_debug/blob/93f414cd572b5c2781df93dbdc068ed13443d05a/LICENSE) |
| taffy.txt | [taffy 0.16.1](https://github.com/DioxusLabs/taffy/blob/d0ab9cf7344d702d2d24774d31e5237bde989c14/LICENSE) |

[SeaHash 4.1.0 的 Cargo 清单](https://docs.rs/crate/seahash/4.1.0/source/Cargo.toml) 标记为 MIT，列出了 ticki 和 Tom Almeida。归档内没有独立的许可证文件，上游 GitLab 未返回可读的原始许可文件。随包保留清单的作者信息，复用不含特定版权行的标准 MIT 条款，并在声明中说明。对外分发前建议进一步核对上游原始声明。

Rust 标准库的单独声明来自本机构建工具链的 share/doc/rust/COPYRIGHT-library.html。
