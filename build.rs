#[cfg(windows)] use std::error::Error;

#[cfg(windows)]
fn main() -> Result<(), Box<dyn Error>> {
    vcpkg::Config::new()
        .emit_includes(true)
        .find_package("ffmpeg")?;

    Ok(())
}
