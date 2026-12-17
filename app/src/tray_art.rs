use tauri::image::Image;

const SIZES: [u32; 4] = [16, 20, 24, 32];

const TRAY: [&[u8]; 4] = [
    include_bytes!("../icons/tray/16.png"),
    include_bytes!("../icons/tray/20.png"),
    include_bytes!("../icons/tray/24.png"),
    include_bytes!("../icons/tray/32.png"),
];

fn slot_for_dpi(dpi: u32) -> usize {
    let want = (16 * dpi + 48) / 96;
    SIZES
        .iter()
        .position(|&s| s >= want)
        .unwrap_or(SIZES.len() - 1)
}

fn decode(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .map_err(|e| format!("tray icon is not a PNG: {e}"))?;
    let size = reader
        .output_buffer_size()
        .ok_or("tray icon is too large")?;
    let mut rgba = vec![0; size];
    let info = reader
        .next_frame(&mut rgba)
        .map_err(|e| format!("tray icon could not be decoded: {e}"))?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err("tray icon must be 8-bit RGBA".into());
    }
    rgba.truncate(info.buffer_size());
    Ok((rgba, info.width, info.height))
}

pub fn icon(dpi: u32) -> Result<Image<'static>, String> {
    let (rgba, w, h) = decode(TRAY[slot_for_dpi(dpi)])?;
    Ok(Image::new_owned(rgba, w, h))
}

#[cfg(windows)]
pub fn for_this_pc() -> Result<Image<'static>, String> {
    // SAFETY: no arguments; reads the system DPI.
    icon(unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_small_icon_size_for_each_scale() {
        assert_eq!(SIZES[slot_for_dpi(96)], 16);
        assert_eq!(SIZES[slot_for_dpi(120)], 20);
        assert_eq!(SIZES[slot_for_dpi(144)], 24);
        assert_eq!(SIZES[slot_for_dpi(168)], 32);
        assert_eq!(SIZES[slot_for_dpi(192)], 32);
        assert_eq!(SIZES[slot_for_dpi(288)], 32);
        assert_eq!(SIZES[slot_for_dpi(72)], 16);
    }

    #[test]
    fn every_tray_icon_is_the_colour_tile_at_its_size() {
        for (i, bytes) in TRAY.iter().enumerate() {
            let (rgba, w, h) = decode(bytes).unwrap();
            assert_eq!((w, h), (SIZES[i], SIZES[i]));
            assert_eq!(rgba.len(), (w * h * 4) as usize);
            let px = |x: u32, y: u32| {
                let o = ((y * w + x) * 4) as usize;
                [rgba[o], rgba[o + 1], rgba[o + 2], rgba[o + 3]]
            };
            assert!(px(0, 0)[3] < 128, "the rounded corner stays clear");
            let edge = px(w / 2, h - 2);
            assert!(
                edge[3] == 255 && edge[2] > edge[0].saturating_add(80),
                "the tile is Electric blue"
            );
            let face = px(w / 2 - w / 4, h / 2);
            assert!(
                face[3] == 255 && face[0] > 230 && face[1] > 230 && face[2] > 230,
                "the face is white"
            );
        }
    }

    #[test]
    fn the_icon_does_not_depend_on_the_taskbar_theme() {
        let image = icon(96).unwrap();
        assert_eq!((image.width(), image.height()), (16, 16));
    }
}
