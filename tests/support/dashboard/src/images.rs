use crate::journal::*;
use std::{fs::File, io, path::Path};
fn decode(dir: &Path, label: &str) -> io::Result<(png::OutputInfo, Vec<u8>)> {
    let p = dir.join(format!("drawable-{label}.png"));
    if !safe(&p) {
        return Err(io::Error::other("captura indisponível"));
    }
    let mut reader = png::Decoder::new(File::open(p)?).read_info()?;
    if reader.output_buffer_size() > 16 * 1024 * 1024 {
        return Err(io::Error::other("captura grande"));
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf)?;
    if info.bit_depth != png::BitDepth::Eight
        || !matches!(info.color_type, png::ColorType::Rgb | png::ColorType::Rgba)
    {
        return Err(io::Error::other("formato incompatível"));
    }
    Ok((info, buf))
}
pub fn compare(log: &Path, session: &str) -> io::Result<String> {
    if !id(session) || !session.starts_with("activity-") {
        return Err(io::Error::other("sem par de capturas"));
    }
    let mut p = log.with_extension("").join(session);
    if !p.is_dir() {
        p = Path::new(ROOT).join(session);
    }
    let (a, first) = decode(&p, "first")?;
    let (b, last) = decode(&p, "close")?;
    if (a.width, a.height, a.color_type) != (b.width, b.height, b.color_type) {
        return Err(io::Error::other("geometrias distintas"));
    }
    let channels = a.color_type.samples();
    let mut total = 0;
    let mut cells = [[0usize; 24]; 12];
    for (i, (x, y)) in first
        .chunks_exact(channels)
        .zip(last.chunks_exact(channels))
        .enumerate()
    {
        if x != y {
            total += 1;
            cells[i / a.width as usize * 12 / a.height as usize]
                [i % a.width as usize * 24 / a.width as usize] += 1
        }
    }
    let mut s = format!(
        "first → close  {}×{}\n{total} pixels diferentes\n",
        a.width, a.height
    );
    for row in cells {
        for n in row {
            s.push(match n {
                0 => '·',
                1..=32 => '░',
                33..=256 => '▒',
                257..=1024 => '▓',
                _ => '█',
            })
        }
        s.push('\n')
    }
    Ok(s)
}
