use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg,
};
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

fn compile_shader(out: &Path, name: &str, entry: PCSTR, profile: PCSTR) {
    let source = include_bytes!("src/model/lighting.hlsl");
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
    println!("cargo:rerun-if-changed=assets/depet.svg");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=src/model/lighting.hlsl");
    compile_shader(&out, "pet.vs", s!("projection"), s!("vs_5_0"));
    compile_shader(&out, "pet.ps", s!("shade"), s!("ps_5_0"));
    // One vector source for Explorer, the settings window, and the tray.
    let tree = usvg::Tree::from_data(
        include_bytes!("assets/depet.svg"),
        &usvg::Options::default(),
    )
    .unwrap();
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    let mut directory = vec![0u8, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for side in sizes {
        let mut pixels = Pixmap::new(side, side).unwrap();
        let scale = side as f32 / tree.size().width();
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale),
            &mut pixels.as_mut(),
        );
        let image = pixels.encode_png().unwrap();
        let offset = 6 + 16 * sizes.len() + images.len();
        // Width/height zero denotes a 256 pixel image in an ICO directory.
        directory.extend_from_slice(&[side as u8, side as u8, 0, 0, 1, 0, 32, 0]);
        directory.extend_from_slice(&(image.len() as u32).to_le_bytes());
        directory.extend_from_slice(&(offset as u32).to_le_bytes());
        images.extend(image);
    }
    directory.extend(images);
    fs::write(out.join("depet.ico"), directory).unwrap();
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
