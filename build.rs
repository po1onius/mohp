use image::{
    ExtendedColorType,
    codecs::ico::{IcoEncoder, IcoFrame},
    imageops::FilterType,
};
use std::{env, error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=mohp.png");
    let target_os = env::var("CARGO_CFG_TARGET_OS")?;
    if target_os == "macos" && env::var("CARGO_CFG_TARGET_ARCH")? != "aarch64" {
        return Err("MOHP 的 macOS 版本仅支持 Apple 芯片（ARM64）".into());
    }
    let out = PathBuf::from(env::var("OUT_DIR")?);
    let logo = image::open("mohp.png")?;
    let scaled = |size| {
        logo.resize_exact(size, size, FilterType::Lanczos3)
            .into_rgba8()
    };
    scaled(72).save(out.join("mohp.png"))?;
    fs::write(out.join("mohp.rgba"), scaled(48).as_raw())?;

    if target_os == "windows" {
        let mut frames = Vec::new();
        for size in [16, 24, 32, 48, 64, 128, 256] {
            frames.push(IcoFrame::as_png(
                &scaled(size),
                size,
                size,
                ExtendedColorType::Rgba8,
            )?);
        }
        IcoEncoder::new(fs::File::create(out.join("mohp.ico"))?).encode_images(&frames)?;
        let resource = out.join("mohp.rc");
        fs::write(&resource, "1 ICON \"mohp.ico\"\n")?;
        embed_resource::compile(resource, embed_resource::ParamsIncludeDirs([&out]))
            .manifest_required()
            .expect("无法嵌入 Windows 应用图标");
    }
    Ok(())
}
