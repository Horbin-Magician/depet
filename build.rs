use std::{
    env, fs,
    path::{Path, PathBuf},
};
use windows::{
    Win32::Graphics::Direct3D::{
        Fxc::{D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile},
        ID3DBlob,
    },
    core::{PCSTR, s},
};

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

fn main() {
    println!("cargo:rerun-if-changed=assets/depet.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=src/model/lighting.hlsl");
    println!("cargo:rerun-if-changed=src/model/cat.hlsl");
    let cat = include_bytes!("src/model/cat.hlsl");
    let props = include_bytes!("src/model/lighting.hlsl");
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
