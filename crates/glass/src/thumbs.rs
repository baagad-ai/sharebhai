use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};

use crate::GlassError;

const ENCODED_BUDGET: usize = 8 << 20;
const SCALED_BUDGET: usize = 8 << 20;
const MAX_DECODED: usize = 4;

pub struct Decoded {
    pub width: usize,
    pub height: usize,
    pub premul_bgra: Vec<u8>,
}

struct Encoded {
    id: u64,
    bytes: Vec<u8>,
    used: u64,
}

struct Source {
    id: u64,
    image: Decoded,
    used: u64,
}

struct Scaled {
    id: u64,
    width: usize,
    height: usize,
    pixels: Vec<u8>,
    used: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThumbStats {
    pub hits: u64,
    pub scaled_builds: u64,
    pub absent: u64,
    pub encoded_bytes: usize,
    pub scaled_bytes: usize,
}

#[derive(Default)]
pub struct Thumbs {
    encoded: Vec<Encoded>,
    encoded_bytes: usize,
    decoded: Vec<Source>,
    scaled: Vec<Scaled>,
    scaled_bytes: usize,
    clock: u64,
    stats: ThumbStats,
    missing: Vec<u64>,
}

pub fn cover_crop(sw: usize, sh: usize, dw: usize, dh: usize) -> (f64, f64, f64, f64) {
    let (sw, sh, dw, dh) = (sw as f64, sh as f64, dw as f64, dh as f64);
    let k = (dw / sw).max(dh / sh);
    let (cw, ch) = (dw / k, dh / k);
    ((sw - cw) / 2.0, (sh - ch) / 2.0, cw, ch)
}

pub fn resample_cover(src: &Decoded, dw: usize, dh: usize) -> Vec<u8> {
    let (cx, cy, cw, ch) = cover_crop(src.width, src.height, dw, dh);
    let mut out = vec![0u8; dw * dh * 4];
    for y in 0..dh {
        let y0 = cy + ch * y as f64 / dh as f64;
        let y1 = cy + ch * (y + 1) as f64 / dh as f64;
        for x in 0..dw {
            let x0 = cx + cw * x as f64 / dw as f64;
            let x1 = cx + cw * (x + 1) as f64 / dw as f64;
            let mut acc = [0.0f64; 4];
            let mut total = 0.0;
            let (iy0, iy1) = (y0.floor() as usize, (y1.ceil() as usize).min(src.height));
            let (ix0, ix1) = (x0.floor() as usize, (x1.ceil() as usize).min(src.width));
            for sy in iy0..iy1 {
                let wy = (y1.min(sy as f64 + 1.0) - y0.max(sy as f64)).max(0.0);
                for sx in ix0..ix1 {
                    let wx = (x1.min(sx as f64 + 1.0) - x0.max(sx as f64)).max(0.0);
                    let weight = wx * wy;
                    let o = (sy * src.width + sx) * 4;
                    for (a, v) in acc.iter_mut().zip(&src.premul_bgra[o..o + 4]) {
                        *a += *v as f64 * weight;
                    }
                    total += weight;
                }
            }
            if total > 0.0 {
                let o = (y * dw + x) * 4;
                for (i, a) in acc.iter().enumerate() {
                    out[o + i] = (a / total + 0.5) as u8;
                }
            }
        }
    }
    out
}

pub fn decode(encoded: &[u8]) -> Result<Decoded, GlassError> {
    let fail = |what: &str, e: windows::core::Error| GlassError::Device(format!("{what}: {e}"));
    // SAFETY: COM calls on this thread; every interface is released when it goes out of scope, and the buffers outlive each call.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| fail("WIC factory", e))?;
        let stream = factory.CreateStream().map_err(|e| fail("WIC stream", e))?;
        stream
            .InitializeFromMemory(encoded)
            .map_err(|e| fail("WIC memory stream", e))?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(|e| fail("WIC decoder", e))?;
        let frame = decoder.GetFrame(0).map_err(|e| fail("WIC frame", e))?;
        let converter = factory
            .CreateFormatConverter()
            .map_err(|e| fail("WIC converter", e))?;
        converter
            .Initialize(
                &frame,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )
            .map_err(|e| fail("WIC convert", e))?;
        let (mut w, mut h) = (0u32, 0u32);
        converter
            .GetSize(&mut w, &mut h)
            .map_err(|e| fail("WIC size", e))?;
        let mut premul_bgra = vec![0u8; w as usize * h as usize * 4];
        converter
            .CopyPixels(std::ptr::null(), w * 4, &mut premul_bgra)
            .map_err(|e| fail("WIC pixels", e))?;
        Ok(Decoded {
            width: w as usize,
            height: h as usize,
            premul_bgra,
        })
    }
}

impl Thumbs {
    pub fn insert(&mut self, id: u64, encoded: &[u8]) -> Result<(), GlassError> {
        let image = decode(encoded)?;
        self.forget(id);
        self.clock += 1;
        self.encoded_bytes += encoded.len();
        self.encoded.push(Encoded {
            id,
            bytes: encoded.to_vec(),
            used: self.clock,
        });
        self.keep_decoded(Source {
            id,
            image,
            used: self.clock,
        });
        while self.encoded_bytes > ENCODED_BUDGET && self.encoded.len() > 1 {
            let oldest = (0..self.encoded.len())
                .min_by_key(|i| self.encoded[*i].used)
                .expect("not empty");
            let gone = self.encoded.swap_remove(oldest);
            self.encoded_bytes -= gone.bytes.len();
            self.decoded.retain(|d| d.id != gone.id);
        }
        self.missing.retain(|m| *m != id);
        Ok(())
    }

    fn forget(&mut self, id: u64) {
        if let Some(i) = self.encoded.iter().position(|e| e.id == id) {
            self.encoded_bytes -= self.encoded.swap_remove(i).bytes.len();
        }
        self.decoded.retain(|d| d.id != id);
        let mut freed = 0;
        self.scaled.retain(|s| {
            if s.id == id {
                freed += s.pixels.len();
            }
            s.id != id
        });
        self.scaled_bytes -= freed;
    }

    fn keep_decoded(&mut self, source: Source) {
        self.decoded.push(source);
        if self.decoded.len() > MAX_DECODED {
            let oldest = (0..self.decoded.len())
                .min_by_key(|i| self.decoded[*i].used)
                .expect("not empty");
            self.decoded.swap_remove(oldest);
        }
    }

    pub fn has(&self, id: u64) -> bool {
        self.encoded.iter().any(|e| e.id == id)
    }

    pub fn stats(&self) -> ThumbStats {
        ThumbStats {
            encoded_bytes: self.encoded_bytes,
            scaled_bytes: self.scaled_bytes,
            ..self.stats
        }
    }

    pub fn take_missing(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.missing)
    }

    pub fn pixels(&mut self, id: u64, width: usize, height: usize) -> Option<&[u8]> {
        self.clock += 1;
        let clock = self.clock;
        if let Some(i) = self
            .scaled
            .iter()
            .position(|s| s.id == id && s.width == width && s.height == height)
        {
            self.scaled[i].used = clock;
            self.stats.hits += 1;
            return Some(&self.scaled[i].pixels);
        }
        if !self.decoded.iter().any(|d| d.id == id) {
            let decoded = self.encoded.iter_mut().find(|e| e.id == id).and_then(|e| {
                e.used = clock;
                decode(&e.bytes).ok()
            });
            match decoded {
                Some(image) => self.keep_decoded(Source {
                    id,
                    image,
                    used: clock,
                }),
                None => {
                    self.stats.absent += 1;
                    if !self.missing.contains(&id) {
                        self.missing.push(id);
                    }
                    return None;
                }
            }
        }
        let source = self.decoded.iter_mut().find(|d| d.id == id)?;
        source.used = clock;
        let pixels = resample_cover(&source.image, width, height);
        self.stats.scaled_builds += 1;
        self.scaled_bytes += pixels.len();
        self.scaled.push(Scaled {
            id,
            width,
            height,
            pixels,
            used: clock,
        });
        while self.scaled_bytes > SCALED_BUDGET && self.scaled.len() > 1 {
            let oldest = (0..self.scaled.len())
                .filter(|i| self.scaled[*i].used != clock)
                .min_by_key(|i| self.scaled[*i].used)?;
            self.scaled_bytes -= self.scaled.swap_remove(oldest).pixels.len();
        }
        let last = self.scaled.iter().position(|s| s.used == clock)?;
        Some(&self.scaled[last].pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: usize, h: usize, px: [u8; 4]) -> Decoded {
        Decoded {
            width: w,
            height: h,
            premul_bgra: px.repeat(w * h),
        }
    }

    #[test]
    fn cover_crops_the_long_side_and_keeps_the_centre() {
        let (x, y, w, h) = cover_crop(300, 100, 120, 80);
        assert!((h - 100.0).abs() < 1e-9 && y == 0.0);
        assert!((w - 150.0).abs() < 1e-9 && (x - 75.0).abs() < 1e-9);
        let (x, y, w, h) = cover_crop(100, 300, 120, 80);
        assert!((w - 100.0).abs() < 1e-9 && x == 0.0);
        assert!((h - 66.666_666).abs() < 1e-3 && (y - 116.666_666).abs() < 1e-3);
    }

    #[test]
    fn a_solid_image_stays_solid_at_any_size() {
        let out = resample_cover(&solid(37, 23, [10, 20, 30, 255]), 120, 80);
        assert!(out.chunks(4).all(|p| p == [10, 20, 30, 255]));
        let out = resample_cover(&solid(480, 320, [200, 100, 50, 255]), 60, 40);
        assert!(out.chunks(4).all(|p| p == [200, 100, 50, 255]));
    }

    #[test]
    fn a_two_by_one_image_averages_when_halved() {
        let img = Decoded {
            width: 2,
            height: 1,
            premul_bgra: vec![0, 0, 0, 255, 200, 200, 200, 255],
        };
        let out = resample_cover(&img, 1, 1);
        assert_eq!(out, vec![100, 100, 100, 255]);
    }

    #[test]
    fn a_png_decodes_to_premultiplied_bgra() {
        let png: &[u8] = &[
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99,
            0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ];
        let image = decode(png).unwrap();
        assert_eq!((image.width, image.height), (1, 1));
        assert_eq!(image.premul_bgra, vec![0, 0, 255, 255]);
    }

    fn encoded_png() -> Vec<u8> {
        vec![
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99,
            0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ]
    }

    #[test]
    fn the_caches_are_bounded_by_bytes_not_count() {
        let mut thumbs = Thumbs::default();
        let png = encoded_png();
        for id in 0..400u64 {
            thumbs.insert(id, &png).unwrap();
            thumbs.pixels(id, 800, 600).unwrap();
        }
        let stats = thumbs.stats();
        assert!(stats.scaled_bytes <= SCALED_BUDGET + 800 * 600 * 4);
        assert!(thumbs.scaled.len() >= 4);
        assert!(stats.encoded_bytes <= ENCODED_BUDGET);
        assert!(thumbs.decoded.len() <= MAX_DECODED);
    }

    #[test]
    fn an_evicted_thumbnail_is_reported_missing_once_and_clears_when_reinserted() {
        let mut thumbs = Thumbs::default();
        assert!(thumbs.pixels(7, 10, 10).is_none());
        assert!(thumbs.pixels(7, 10, 10).is_none());
        assert_eq!(thumbs.take_missing(), vec![7]);
        thumbs.insert(7, &encoded_png()).unwrap();
        assert!(thumbs.pixels(7, 10, 10).is_some());
        assert!(thumbs.take_missing().is_empty());
        assert_eq!(thumbs.stats().absent, 2);
    }

    #[test]
    fn a_second_draw_at_the_same_size_is_a_hit() {
        let mut thumbs = Thumbs::default();
        thumbs.insert(1, &encoded_png()).unwrap();
        thumbs.pixels(1, 20, 20).unwrap();
        thumbs.pixels(1, 20, 20).unwrap();
        let stats = thumbs.stats();
        assert_eq!((stats.hits, stats.scaled_builds), (1, 1));
    }

    #[test]
    fn an_encoded_thumbnail_survives_losing_its_decoded_copy() {
        let mut thumbs = Thumbs::default();
        let png = encoded_png();
        for id in 0..10u64 {
            thumbs.insert(id, &png).unwrap();
        }
        assert!(thumbs.pixels(0, 8, 8).is_some());
    }
}
