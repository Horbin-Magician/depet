#[cfg(windows)]
use std::{
    env, fs,
    path::{Path, PathBuf},
};
#[cfg(windows)]
use windows::{
    Win32::Graphics::Direct3D::{
        Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile},
        ID3DBlob,
    },
    core::{PCSTR, s},
};

#[cfg(windows)]
fn compile_shader(out: &Path, source: &[u8], name: &str, entry: PCSTR, profile: PCSTR) {
    let mut program = None;
    let mut log = None;
    let bytes = |blob: &ID3DBlob| unsafe {
        std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize())
            .to_vec()
    };
    // fxc runs only on the build machine. The standalone app embeds bytecode.
    let status = unsafe {
        D3DCompile(
            source.as_ptr().cast(),
            source.len(),
            s!("lighting.hlsl"),
            None,
            None,
            entry,
            profile,
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut program,
            Some(&mut log),
        )
    };
    if let Err(err) = status {
        let details = log.as_ref().map(bytes).unwrap_or_default();
        panic!(
            "Cannot compile {name} ({err})\n{}",
            String::from_utf8_lossy(&details)
        );
    }
    fs::write(out.join(name), bytes(&program.expect("shader program"))).unwrap();
}

// Resolve the local include before passing the same shader to FXC and Metal.
// Neither runtime needs shader files on disk.
fn character_source() -> String {
    println!("cargo:rerun-if-changed=src/model/cat.hlsl");
    println!("cargo:rerun-if-changed=src/model/westie.hlsl");
    println!("cargo:rerun-if-changed=src/model/yarn.hlsl");
    include_str!("src/model/cat.hlsl")
        .replace(
            r#"#include "westie.hlsl""#,
            include_str!("src/model/westie.hlsl"),
        )
        .replace(
            r#"#include "yarn.hlsl""#,
            include_str!("src/model/yarn.hlsl"),
        )
}

#[cfg(windows)]
fn main() {
    println!("cargo:rerun-if-changed=assets/depet.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=src/model/lighting.hlsl");
    let source = character_source();
    let cat = source.as_bytes();
    let props = include_str!("src/model/lighting.hlsl").replace(
        r#"#include "yarn.hlsl""#,
        include_str!("src/model/yarn.hlsl"),
    );
    let props = props.as_bytes();
    // Match the original Windows shader entry points, profiles and compiler flags.
    compile_shader(&out, cat, "cat.vs", s!("vs"), s!("vs_4_0"));
    compile_shader(&out, cat, "cat.ps", s!("fs"), s!("ps_4_0"));
    // The solid coat has no sharp markings. On software devices we can
    // keep the analytic edge coverage without four extra samples at edges.
    let mut cpu = cat.to_vec();
    cpu.extend_from_slice(
        b"\nfloat4 cpu_fs(float4 at : SV_Position) : SV_Target { return shade(at.xy); }\n",
    );
    compile_shader(&out, &cpu, "cat-cpu.ps", s!("cpu_fs"), s!("ps_4_0"));
    compile_shader(&out, props, "props.vs", s!("projection"), s!("vs_5_0"));
    compile_shader(&out, props, "props.ps", s!("shade"), s!("ps_5_0"));
    // Generated from the same 3D head as the desktop pet by examples/studio.rs.
    // The build itself needs no interactive display or GPU.
    fs::write(out.join("depet.ico"), include_bytes!("assets/depet.ico")).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let parts = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let rc = out.join("depet.rc");
    fs::write(
        &rc,
        format!(
            r#"
1 ICON "depet.ico"
1 VERSIONINFO
FILEVERSION {parts}
PRODUCTVERSION {parts}
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "DePet Desktop Companion"
            VALUE "InternalName", "depet"
            VALUE "OriginalFilename", "DePet.exe"
            VALUE "ProductName", "DePet"
            VALUE "FileVersion", "{version}"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
        ),
    )
    .unwrap();
    embed_resource::compile(rc, embed_resource::ParamsIncludeDirs([out]))
        .manifest_required()
        .unwrap();
}

#[cfg(target_os = "macos")]
fn main() {
    metal_source();
    for source in ["src/model/lighting.hlsl", "src/macos/shaders.metal"] {
        println!("cargo:rerun-if-changed={source}");
    }
    let mut build = cc::Build::new();
    for source in [
        "src/macos/desktop.m",
        "src/macos/renderer.m",
        "src/macos/effects.m",
    ] {
        println!("cargo:rerun-if-changed={source}");
        build.file(source);
    }
    build.flag("-fobjc-arc").compile("depet_macos");
    for framework in [
        "AppKit",
        "Metal",
        "CoreGraphics",
        "Carbon",
        "IOKit",
        "ServiceManagement",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}

// Keep the supplied HLSL as the single source of the coat, face and yarn math.
// Metal takes the same packed uniforms and bones as explicit arguments.
#[cfg(target_os = "macos")]
fn metal_source() {
    let cat = character_source();
    let template = include_str!("src/macos/shaders.metal");
    let structs = cat.split_once("cbuffer C0").unwrap().0;
    let math = &cat[cat.find("float cross2").unwrap()..cat.find("float4 fs(").unwrap()];
    let math = math
        .replace("[loop] ", "")
        .replace("[unroll] ", "")
        .replace(
            "float4 shade(float2 at)",
            "float4 shade(float2 at, constant U& u, constant Prim* pr)",
        )
        .replace(
            "float4 westie(float2 at)",
            "float4 westie(float2 at, constant U& u, constant Prim* pr)",
        )
        .replace("return westie(at);", "return westie(at, u, pr);")
        .replace("((float3)(1))", "float3(1)")
        .replace("((float3)(.33))", "float3(.33)")
        .replace("((float3)(.1))", "float3(.1)");
    let fs = &cat[cat.find("float4 c = shade(pos.xy)").unwrap()..];
    let source = template
        .replace("// CAT_MATH", &format!("{structs}\n{math}"))
        .replace("// CAT_FRAGMENT", fs)
        .replace("lerp(", "mix(")
        .replace("frac(", "fract(");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("depet.metal"), source).unwrap();
}
