use sharebhai_glass::{Appearance, Bitmap, Glass, Surface};
use std::path::Path;
use std::process::ExitCode;

fn straight_rgba(bitmap: &Bitmap) -> Vec<u8> {
    bitmap
        .premul_bgra
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let a = p[3] as u32;
            let un = |c: u8| {
                (c as u32 * 255 + a / 2)
                    .checked_div(a)
                    .unwrap_or(0)
                    .min(255) as u8
            };
            [un(p[2]), un(p[1]), un(p[0]), p[3]]
        })
        .collect()
}

fn write_png(path: &Path, bitmap: &Bitmap) -> Result<(), String> {
    let (w, h, rgba) = if bitmap.width == 0 || bitmap.height == 0 {
        (1, 1, vec![0, 0, 0, 0])
    } else {
        (bitmap.width, bitmap.height, straight_rgba(bitmap))
    };
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgba).map_err(|e| e.to_string())?;
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}

fn run(args: &[String]) -> Result<String, String> {
    let [view, scale, out] = args else {
        return Err("usage: render_fixture <view.json> <scale> <out.png>".into());
    };
    let scale: f64 = scale
        .parse()
        .ok()
        .filter(|s: &f64| s.is_finite() && *s > 0.0)
        .ok_or("scale must be a positive number")?;
    let text = std::fs::read_to_string(view).map_err(|e| format!("cannot read {view}: {e}"))?;
    let surface: Surface =
        serde_json::from_str(&text).map_err(|e| format!("{view} is not a Surface: {e}"))?;
    let mut glass = Glass::new(Appearance::default()).map_err(|e| e.to_string())?;
    let scene = glass.layout(&surface, scale);
    let bitmap = glass.paint(&scene);
    write_png(Path::new(out), &bitmap)?;
    Ok(format!("{out}: {}x{}", bitmap.width, bitmap.height))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("render_fixture: {why}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(path: &Path) -> (u32, u32, Vec<u8>) {
        let mut reader =
            png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).unwrap()))
                .read_info()
                .unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba);
        buf.truncate(info.buffer_size());
        (info.width, info.height, buf)
    }

    #[test]
    fn a_premultiplied_bgra_bitmap_becomes_a_straight_rgba_png() {
        let bitmap = Bitmap {
            width: 3,
            height: 1,
            premul_bgra: vec![0, 0, 255, 255, 255, 0, 0, 255, 0, 0, 128, 128],
        };
        let path = std::env::temp_dir().join(format!("render-fixture-{}.png", std::process::id()));
        write_png(&path, &bitmap).unwrap();
        let (w, h, rgba) = decode(&path);
        assert_eq!((w, h), (3, 1));
        assert_eq!(&rgba[0..4], &[255, 0, 0, 255], "BGRA red must stay red");
        assert_eq!(&rgba[4..8], &[0, 0, 255, 255], "BGRA blue must stay blue");
        assert_eq!(
            &rgba[8..12],
            &[255, 0, 0, 128],
            "half alpha is un-premultiplied"
        );
    }

    #[test]
    fn an_empty_bitmap_writes_a_transparent_pixel() {
        let path =
            std::env::temp_dir().join(format!("render-fixture-empty-{}.png", std::process::id()));
        write_png(&path, &Bitmap::empty()).unwrap();
        assert_eq!(decode(&path), (1, 1, vec![0, 0, 0, 0]));
    }
}
