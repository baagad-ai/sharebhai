use std::collections::HashMap;

use windows::Win32::Graphics::DirectWrite::*;
use windows::core::{Interface, PCWSTR};

use crate::GlassError;
use crate::text::{LineBox, chromium_line};

pub const OUTFIT: &str = "Outfit";
pub const MONO: &str = "JetBrains Mono";

pub const FONT_FILES: [(&str, u16, &[u8]); 5] = [
    (
        OUTFIT,
        400,
        include_bytes!("../fonts/outfit-latin-400-normal.woff2"),
    ),
    (
        OUTFIT,
        500,
        include_bytes!("../fonts/outfit-latin-500-normal.woff2"),
    ),
    (
        OUTFIT,
        600,
        include_bytes!("../fonts/outfit-latin-600-normal.woff2"),
    ),
    (
        MONO,
        400,
        include_bytes!("../fonts/jetbrains-mono-latin-400-normal.woff2"),
    ),
    (
        MONO,
        600,
        include_bytes!("../fonts/jetbrains-mono-latin-600-normal.woff2"),
    ),
];

fn font_err(what: &str, e: windows::core::Error) -> GlassError {
    GlassError::Font(format!("{what}: {e}"))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunStyle {
    pub size: f64,
    pub weight: u16,
    pub mono: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flow {
    pub width: f64,
    pub anywhere: bool,
    pub line: f64,
    pub baseline: f64,
    pub tracking: f64,
}

type FormatKey = (bool, u16, u32);

unsafe fn unpack(factory: &IDWriteFactory5, packed: &[u8]) -> windows::core::Result<Vec<u8>> {
    // SAFETY: the caller keeps `packed` alive; the stream's fragment is copied before it is released.
    unsafe {
        let kind = factory.AnalyzeContainerType(packed.as_ptr().cast(), packed.len() as u32);
        let stream = factory.UnpackFontFile(kind, packed.as_ptr().cast(), packed.len() as u32)?;
        let size = stream.GetFileSize()?;
        let mut fragment = std::ptr::null_mut();
        let mut context = std::ptr::null_mut();
        stream.ReadFileFragment(&mut fragment, 0, size, &mut context)?;
        let bytes = std::slice::from_raw_parts(fragment as *const u8, size as usize).to_vec();
        stream.ReleaseFileFragment(context);
        Ok(bytes)
    }
}

pub struct Fonts {
    pub factory: IDWriteFactory5,
    collection: IDWriteFontCollection1,
    _loader: IDWriteInMemoryFontFileLoader,
    _sfnt: Vec<Vec<u8>>,
    formats: HashMap<FormatKey, IDWriteTextFormat>,
    ellipsis: HashMap<FormatKey, IDWriteInlineObject>,
}

impl Fonts {
    pub fn new() -> Result<Fonts, GlassError> {
        // SAFETY: plain COM calls on a factory this function owns; the font data is 'static and outlives the loader.
        unsafe {
            let factory: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)
                .map_err(|e| font_err("DWriteCreateFactory", e))?;
            let loader = factory
                .CreateInMemoryFontFileLoader()
                .map_err(|e| font_err("CreateInMemoryFontFileLoader", e))?;
            factory
                .RegisterFontFileLoader(&loader)
                .map_err(|e| font_err("RegisterFontFileLoader", e))?;
            let builder = factory
                .CreateFontSetBuilder()
                .map_err(|e| font_err("CreateFontSetBuilder", e))?;
            let mut unpacked: Vec<Vec<u8>> = Vec::new();
            for (name, weight, packed) in FONT_FILES {
                let sfnt = unpack(&factory, packed)
                    .map_err(|e| font_err(&format!("{name} {weight} unpack"), e))?;
                unpacked.push(sfnt);
                let bytes = unpacked.last().expect("just pushed");
                let file = loader
                    .CreateInMemoryFontFileReference(
                        &factory,
                        bytes.as_ptr().cast(),
                        bytes.len() as u32,
                        None::<&windows::core::IUnknown>,
                    )
                    .map_err(|e| font_err(&format!("{name} {weight} reference"), e))?;
                let face = factory
                    .CreateFontFaceReference(&file, 0, DWRITE_FONT_SIMULATIONS_NONE)
                    .map_err(|e| font_err(&format!("{name} {weight} face"), e))?;
                let family: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
                let weight_text: Vec<u16> = format!("{weight}\0").encode_utf16().collect();
                let five: Vec<u16> = "5\0".encode_utf16().collect();
                let zero: Vec<u16> = "0\0".encode_utf16().collect();
                let locale: Vec<u16> = "en-us\0".encode_utf16().collect();
                let prop = |id, value: &Vec<u16>| DWRITE_FONT_PROPERTY {
                    propertyId: id,
                    propertyValue: PCWSTR(value.as_ptr()),
                    localeName: PCWSTR(locale.as_ptr()),
                };
                let props = [
                    prop(DWRITE_FONT_PROPERTY_ID_FAMILY_NAME, &family),
                    prop(DWRITE_FONT_PROPERTY_ID_WEIGHT, &weight_text),
                    prop(DWRITE_FONT_PROPERTY_ID_STRETCH, &five),
                    prop(DWRITE_FONT_PROPERTY_ID_STYLE, &zero),
                ];
                builder
                    .AddFontFaceReference(&face, &props)
                    .map_err(|e| font_err(&format!("{name} {weight} add"), e))?;
            }
            let set = builder
                .CreateFontSet()
                .map_err(|e| font_err("CreateFontSet", e))?;
            let collection = factory
                .CreateFontCollectionFromFontSet(&set)
                .map_err(|e| font_err("CreateFontCollectionFromFontSet", e))?;
            Ok(Fonts {
                factory,
                collection,
                _loader: loader,
                _sfnt: unpacked,
                formats: HashMap::new(),
                ellipsis: HashMap::new(),
            })
        }
    }

    pub fn family_count(&self) -> u32 {
        // SAFETY: reads from a collection this struct owns.
        unsafe { self.collection.GetFontFamilyCount() }
    }

    pub fn family_names(&self) -> Vec<String> {
        // SAFETY: indexes within GetFontFamilyCount; buffers are sized from GetStringLength.
        unsafe {
            (0..self.collection.GetFontFamilyCount())
                .filter_map(|i| {
                    let family = self.collection.GetFontFamily(i).ok()?;
                    let names = family.GetFamilyNames().ok()?;
                    let len = names.GetStringLength(0).ok()? as usize;
                    let mut buf = vec![0u16; len + 1];
                    names.GetString(0, &mut buf).ok()?;
                    Some(String::from_utf16_lossy(&buf[..len]))
                })
                .collect()
        }
    }

    pub fn weights_of(&self, family: &str) -> Vec<u16> {
        // SAFETY: COM calls on collection-owned objects.
        unsafe {
            let wide: Vec<u16> = family.encode_utf16().chain(Some(0)).collect();
            let mut index = 0u32;
            let mut exists = windows::core::BOOL(0);
            if self
                .collection
                .FindFamilyName(PCWSTR(wide.as_ptr()), &mut index, &mut exists)
                .is_err()
                || !exists.as_bool()
            {
                return Vec::new();
            }
            let Ok(fam) = self.collection.GetFontFamily(index) else {
                return Vec::new();
            };
            (0..fam.GetFontCount())
                .filter_map(|i| fam.GetFont(i).ok())
                .filter(|f| f.GetSimulations() == DWRITE_FONT_SIMULATIONS_NONE)
                .map(|f| f.GetWeight().0 as u16)
                .collect()
        }
    }

    pub fn line_box(&self, style: RunStyle, line_px: f64) -> Result<LineBox, GlassError> {
        let family = if style.mono { MONO } else { OUTFIT };
        // SAFETY: COM calls on collection-owned objects; `metrics` is a plain out struct.
        unsafe {
            let wide: Vec<u16> = family.encode_utf16().chain(Some(0)).collect();
            let mut index = 0u32;
            let mut exists = windows::core::BOOL(0);
            self.collection
                .FindFamilyName(PCWSTR(wide.as_ptr()), &mut index, &mut exists)
                .map_err(|e| font_err("FindFamilyName", e))?;
            if !exists.as_bool() {
                return Err(GlassError::Font(format!(
                    "{family} is not in the collection"
                )));
            }
            let fam = self
                .collection
                .GetFontFamily(index)
                .map_err(|e| font_err("GetFontFamily", e))?;
            let font = fam
                .GetFirstMatchingFont(
                    DWRITE_FONT_WEIGHT(style.weight as i32),
                    DWRITE_FONT_STRETCH_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                )
                .map_err(|e| font_err("GetFirstMatchingFont", e))?;
            let mut m = DWRITE_FONT_METRICS::default();
            font.GetMetrics(&mut m);
            Ok(chromium_line(
                m.ascent as f64,
                m.descent as f64,
                m.designUnitsPerEm as f64,
                style.size,
                line_px,
            ))
        }
    }

    fn format(&mut self, style: RunStyle) -> Result<IDWriteTextFormat, GlassError> {
        let key = (style.mono, style.weight, (style.size as f32).to_bits());
        if let Some(f) = self.formats.get(&key) {
            return Ok(f.clone());
        }
        let family = if style.mono { MONO } else { OUTFIT };
        let wide: Vec<u16> = family.encode_utf16().chain(Some(0)).collect();
        let locale: Vec<u16> = "en-us\0".encode_utf16().collect();
        // SAFETY: the wide strings are NUL-terminated and live across the call.
        let format = unsafe {
            let f = self
                .factory
                .CreateTextFormat(
                    PCWSTR(wide.as_ptr()),
                    &self.collection,
                    DWRITE_FONT_WEIGHT(style.weight as i32),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    style.size as f32,
                    PCWSTR(locale.as_ptr()),
                )
                .map_err(|e| font_err("CreateTextFormat", e))?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)
                .map_err(|e| font_err("SetWordWrapping", e))?;
            f
        };
        self.formats.insert(key, format.clone());
        Ok(format)
    }

    pub fn layout(
        &mut self,
        text: &str,
        style: RunStyle,
        max_width: f64,
    ) -> Result<IDWriteTextLayout, GlassError> {
        let format = self.format(style)?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: `wide` outlives the call; the layout copies the string.
        unsafe {
            let layout = self
                .factory
                .CreateTextLayout(&wide, &format, max_width as f32, 1000.0)
                .map_err(|e| font_err("CreateTextLayout", e))?;
            Ok(layout)
        }
    }

    pub fn styled_layout(
        &mut self,
        text: &str,
        em: Option<&str>,
        style: RunStyle,
        max_width: f64,
    ) -> Result<(IDWriteTextLayout, Option<DWRITE_TEXT_RANGE>), GlassError> {
        let full = match em {
            Some(e) => format!("{text} {e}"),
            None => text.to_string(),
        };
        let layout = self.layout(&full, style, max_width)?;
        let range = em.map(|e| DWRITE_TEXT_RANGE {
            startPosition: text.encode_utf16().count() as u32,
            length: 1 + e.encode_utf16().count() as u32,
        });
        if let Some(range) = range {
            // SAFETY: the range lies inside the layout's string by construction.
            unsafe {
                layout
                    .SetFontWeight(DWRITE_FONT_WEIGHT(400), range)
                    .map_err(|e| font_err("em weight", e))?;
            }
        }
        Ok((layout, range))
    }

    pub fn flow_layout(
        &mut self,
        text: &str,
        em: Option<&str>,
        style: RunStyle,
        flow: &Flow,
    ) -> Result<(IDWriteTextLayout, Option<DWRITE_TEXT_RANGE>), GlassError> {
        let (layout, range) = self.styled_layout(text, em, style, flow.width.max(1.0))?;
        // SAFETY: plain setters on the layout created above.
        unsafe {
            let wrapping = if flow.anywhere {
                DWRITE_WORD_WRAPPING_EMERGENCY_BREAK
            } else {
                DWRITE_WORD_WRAPPING_WRAP
            };
            layout
                .SetWordWrapping(wrapping)
                .map_err(|e| font_err("SetWordWrapping", e))?;
            layout
                .SetLineSpacing(
                    DWRITE_LINE_SPACING_METHOD_UNIFORM,
                    flow.line as f32,
                    flow.baseline as f32,
                )
                .map_err(|e| font_err("SetLineSpacing", e))?;
            if flow.tracking != 0.0 {
                self.track(&layout, flow.tracking, text, em)?;
            }
        }
        Ok((layout, range))
    }

    pub fn track(
        &self,
        layout: &IDWriteTextLayout,
        tracking: f64,
        text: &str,
        em: Option<&str>,
    ) -> Result<(), GlassError> {
        let len = text.encode_utf16().count() + em.map_or(0, |e| 1 + e.encode_utf16().count());
        let spaced: IDWriteTextLayout1 = layout
            .cast()
            .map_err(|e| font_err("IDWriteTextLayout1", e))?;
        let range = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: len as u32,
        };
        // SAFETY: the range covers exactly the layout's string; the typography object is owned here.
        unsafe {
            spaced
                .SetCharacterSpacing(0.0, tracking as f32, 0.0, range)
                .map_err(|e| font_err("SetCharacterSpacing", e))?;
            let typography = self
                .factory
                .CreateTypography()
                .map_err(|e| font_err("CreateTypography", e))?;
            typography
                .AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_STANDARD_LIGATURES,
                    parameter: 0,
                })
                .map_err(|e| font_err("AddFontFeature", e))?;
            for tag in [
                DWRITE_FONT_FEATURE_TAG_KERNING,
                DWRITE_FONT_FEATURE_TAG_CONTEXTUAL_ALTERNATES,
                DWRITE_FONT_FEATURE_TAG_LOCALIZED_FORMS,
                DWRITE_FONT_FEATURE_TAG_REQUIRED_LIGATURES,
                DWRITE_FONT_FEATURE_TAG_GLYPH_COMPOSITION_DECOMPOSITION,
                DWRITE_FONT_FEATURE_TAG_MARK_POSITIONING,
                DWRITE_FONT_FEATURE_TAG_MARK_TO_MARK_POSITIONING,
            ] {
                typography
                    .AddFontFeature(DWRITE_FONT_FEATURE {
                        nameTag: tag,
                        parameter: 1,
                    })
                    .map_err(|e| font_err("AddFontFeature", e))?;
            }
            layout
                .SetTypography(&typography, range)
                .map_err(|e| font_err("SetTypography", e))
        }
    }

    pub fn clamp_lines(
        &mut self,
        text: &str,
        style: RunStyle,
        flow: &Flow,
        max_lines: usize,
    ) -> Result<(String, usize), GlassError> {
        let (layout, _) = self.flow_layout(text, None, style, flow)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: plain out struct.
        unsafe {
            layout
                .GetMetrics(&mut metrics)
                .map_err(|e| font_err("GetMetrics", e))?;
        }
        let lines = metrics.lineCount as usize;
        if lines <= max_lines {
            return Ok((text.to_string(), lines));
        }
        let mut lengths = vec![DWRITE_LINE_METRICS::default(); lines];
        let mut count = 0u32;
        // SAFETY: the buffer holds every line.
        unsafe {
            layout
                .GetLineMetrics(Some(&mut lengths), &mut count)
                .map_err(|e| font_err("GetLineMetrics", e))?;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        let before: usize = lengths[..max_lines - 1]
            .iter()
            .map(|l| l.length as usize)
            .sum();
        let end: usize = before + lengths[max_lines - 1].length as usize;
        let prefix = String::from_utf16_lossy(&units[..before]);
        let last = &units[before..end.min(units.len())];
        let mut keep = last.len();
        loop {
            let mut candidate = String::from_utf16_lossy(&last[..keep]);
            candidate.truncate(candidate.trim_end().len());
            candidate.push('\u{2026}');
            let width = Self::width_of(&self.layout(&candidate, style, 100_000.0)?);
            if width <= flow.width + 0.01 || keep == 0 {
                return Ok((format!("{prefix}{candidate}"), max_lines));
            }
            keep -= 1;
        }
    }

    pub fn trim_with_ellipsis(
        &mut self,
        layout: &IDWriteTextLayout,
        style: RunStyle,
    ) -> Result<(), GlassError> {
        let key = (style.mono, style.weight, (style.size as f32).to_bits());
        let format = self.format(style)?;
        if !self.ellipsis.contains_key(&key) {
            // SAFETY: the format is alive for the call.
            let sign = unsafe {
                self.factory
                    .CreateEllipsisTrimmingSign(&format)
                    .map_err(|e| font_err("CreateEllipsisTrimmingSign", e))?
            };
            self.ellipsis.insert(key, sign);
        }
        let sign = &self.ellipsis[&key];
        let options = DWRITE_TRIMMING {
            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            delimiter: 0,
            delimiterCount: 0,
        };
        // SAFETY: `options` is a plain struct living across the call.
        unsafe {
            layout
                .SetTrimming(&options, sign)
                .map_err(|e| font_err("SetTrimming", e))
        }
    }

    pub fn width_of(layout: &IDWriteTextLayout) -> f64 {
        let mut m = DWRITE_TEXT_METRICS::default();
        // SAFETY: `m` is a plain out struct.
        unsafe {
            let _ = layout.GetMetrics(&mut m);
        }
        m.widthIncludingTrailingWhitespace as f64
    }

    pub fn first_baseline(layout: &IDWriteTextLayout) -> f64 {
        let mut count = 0u32;
        let mut lines = [DWRITE_LINE_METRICS::default(); 16];
        // SAFETY: the buffer holds sixteen lines; DirectWrite fills the first lines even when the layout has more, and reports the real count separately.
        unsafe {
            let _ = layout.GetLineMetrics(Some(&mut lines), &mut count);
        }
        lines[0].baseline as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_woff2_files_load_into_one_collection_with_two_families() {
        let fonts = Fonts::new().unwrap();
        let mut names = fonts.family_names();
        names.sort();
        assert_eq!(
            names,
            vec!["JetBrains Mono".to_string(), "Outfit".to_string()]
        );
    }

    #[test]
    fn outfit_has_three_weights_and_the_mono_regular() {
        let fonts = Fonts::new().unwrap();
        let mut o = fonts.weights_of(OUTFIT);
        o.sort();
        assert_eq!(o, vec![400, 500, 600]);
        assert!(fonts.weights_of(MONO).contains(&400));
    }

    #[test]
    fn the_bundled_fonts_are_the_files_the_web_ships() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../web/node_modules/@fontsource");
        if !root.exists() {
            return;
        }
        for (family, weight, bytes) in FONT_FILES {
            let pkg = if family == OUTFIT {
                "outfit"
            } else {
                "jetbrains-mono"
            };
            let name = format!("{pkg}-latin-{weight}-normal.woff2");
            let web = std::fs::read(root.join(pkg).join("files").join(&name)).unwrap();
            assert_eq!(web, bytes, "{name} differs from @fontsource");
        }
    }

    fn body() -> RunStyle {
        RunStyle {
            size: 14.0,
            weight: 400,
            mono: false,
        }
    }

    fn flow(width: f64) -> Flow {
        Flow {
            width,
            anywhere: true,
            line: 20.0,
            baseline: 15.0,
            tracking: 0.0,
        }
    }

    #[test]
    fn short_text_keeps_its_words_and_its_line_count() {
        let mut fonts = Fonts::new().unwrap();
        let (shown, lines) = fonts
            .clamp_lines("Meet at the gate", body(), &flow(386.0), 3)
            .unwrap();
        assert_eq!((shown.as_str(), lines), ("Meet at the gate", 1));
    }

    #[test]
    fn text_past_the_clamp_ends_in_an_ellipsis_on_the_last_allowed_line() {
        let mut fonts = Fonts::new().unwrap();
        let long = "Flight BA 142 lands at 18:05, terminal 5. Gate changes will be on the board. Please do not wait at arrivals, the taxi is booked and the driver has your name on a sign. Call me if anything changes before then.";
        let (shown, lines) = fonts.clamp_lines(long, body(), &flow(386.0), 3).unwrap();
        assert_eq!(lines, 3);
        assert!(shown.ends_with('\u{2026}'));
        assert!(shown.len() < long.len());
        let (again, again_lines) = fonts.clamp_lines(&shown, body(), &flow(386.0), 3).unwrap();
        assert_eq!((again, again_lines), (shown, 3));
    }

    #[test]
    fn a_14px_body_line_is_18_tall_in_a_20px_line() {
        let fonts = Fonts::new().unwrap();
        let line = fonts
            .line_box(
                RunStyle {
                    size: 14.0,
                    weight: 500,
                    mono: false,
                },
                20.0,
            )
            .unwrap();
        assert_eq!(line.ascent + line.descent, 18.0);
        assert_eq!(line.baseline, 1.0 + line.ascent);
    }
}
