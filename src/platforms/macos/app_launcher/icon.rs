//! Host rasterization of bounded PNG or locally generated vector artwork.
use std::{
    fs::{self, File},
    io::{self, ErrorKind::InvalidData, Write},
    path::Path,
    process::Stdio,
};

/// Called only in the launcher's private, unpublished Resources directory.
pub(super) fn write(artwork: &[u8], output: &Path) -> io::Result<()> {
    let source = output.with_extension(if artwork.starts_with(b"<svg ") {
        "svg"
    } else {
        "png"
    });
    let png = output.with_extension("raster.png");
    File::create_new(&source)?.write_all(artwork)?;
    let result = (|| {
        let status = crate::platforms::process::sealed("/usr/bin/sips")
            .env_clear()
            .args(["-s", "format", "png", "-z", "1024", "1024"])
            .arg(&source)
            .arg("--out")
            .arg(&png)
            .stdout(Stdio::null())
            .status()?;
        if !status.success() || fs::metadata(&png)?.len() > 8 << 20 {
            return Err(InvalidData.into());
        }
        let bytes = fs::read(&png)?;
        if !bytes.starts_with(b"\x89PNG\r\n\x1a\n")
            || bytes.get(16..24) != Some(&[0, 0, 4, 0, 0, 0, 4, 0])
        {
            return Err(InvalidData.into());
        }
        // ic10 is the PNG representation for 512 points at Retina scale.
        let size = bytes.len() as u32;
        let mut file = File::create_new(output)?;
        file.write_all(b"icns")?;
        file.write_all(&(size + 16).to_be_bytes())?;
        file.write_all(b"ic10")?;
        file.write_all(&(size + 8).to_be_bytes())?;
        file.write_all(&bytes)
    })();
    fs::remove_file(source)?;
    if png.try_exists()? {
        fs::remove_file(png)?;
    }
    result
}
