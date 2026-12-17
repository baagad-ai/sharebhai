//! Things only the Windows shell can do: thumbnails, free disk space, opening a
//! file and showing it in Explorer. Everything here is local; nothing touches
//! the network.

use std::path::Path;

/// Free bytes on the volume that holds `dir`. Unknown (non-Windows) counts as plenty.
#[cfg(windows)]
pub fn free_bytes(dir: &Path) -> u64 {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::HSTRING;

    let mut free = 0u64;
    // SAFETY: `free` outlives the call; the path is a valid wide string.
    let ok = unsafe {
        GetDiskFreeSpaceExW(&HSTRING::from(dir.as_os_str()), Some(&mut free), None, None)
    };
    if ok.is_ok() { free } else { u64::MAX }
}

#[cfg(not(windows))]
pub fn free_bytes(_dir: &Path) -> u64 {
    u64::MAX
}

/// Make a PNG thumbnail of `src` with the Windows Shell (the same one Explorer
/// uses), up to 256 px. Returns false when the shell has no thumbnail for it.
#[cfg(windows)]
pub fn thumbnail(src: &Path, dest: &Path) -> bool {
    use std::ffi::c_void;

    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDIBits, GetObjectW, HGDIOBJ,
    };
    use windows::Win32::System::Com::{
        COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, IBindCtx,
    };
    use windows::Win32::UI::Shell::{
        IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
        SIIGBF_THUMBNAILONLY,
    };
    use windows::core::HSTRING;

    // SAFETY: COM calls on this thread, paired init and uninit; the bitmap
    // handle is ours until DeleteObject, and the buffers outlive each call.
    unsafe {
        let inited = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let made = (|| -> Option<(u32, u32, Vec<u8>)> {
            let factory: IShellItemImageFactory =
                SHCreateItemFromParsingName(&HSTRING::from(src.as_os_str()), None::<&IBindCtx>)
                    .map_err(|e| tracing::debug!("thumbnail: no shell item: {e}"))
                    .ok()?;
            let hbmp = factory
                .GetImage(
                    SIZE { cx: 256, cy: 256 },
                    SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK,
                )
                .map_err(|e| tracing::debug!("thumbnail: the shell has none: {e}"))
                .ok()?;
            let mut bm = BITMAP::default();
            let got = GetObjectW(
                HGDIOBJ(hbmp.0),
                size_of::<BITMAP>() as i32,
                Some(&mut bm as *mut _ as *mut c_void),
            );
            let (w, h) = (bm.bmWidth, bm.bmHeight);
            if got == 0 || w <= 0 || h <= 0 {
                let _ = DeleteObject(HGDIOBJ(hbmp.0));
                return None;
            }
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
            let dc = CreateCompatibleDC(None);
            let lines = GetDIBits(
                dc,
                hbmp,
                0,
                h as u32,
                Some(buf.as_mut_ptr() as *mut c_void),
                &mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteDC(dc);
            let _ = DeleteObject(HGDIOBJ(hbmp.0));
            (lines != 0).then_some((w as u32, h as u32, buf))
        })();
        if inited {
            CoUninitialize();
        }
        let Some((w, h, mut px)) = made else {
            return false;
        };
        to_rgba(&mut px);
        encode_png(dest, w, h, &px)
    }
}

#[cfg(not(windows))]
pub fn thumbnail(_src: &Path, _dest: &Path) -> bool {
    false
}

/// The shell hands back BGRA with premultiplied alpha. PNG wants straight RGBA.
/// A bitmap with no alpha at all (all zero) is treated as opaque.
pub fn to_rgba(px: &mut [u8]) {
    let any_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    for p in px.as_chunks_mut::<4>().0 {
        let a = if any_alpha { p[3] } else { 255 };
        let un = |c: u8| {
            if a == 0 || a == 255 {
                c
            } else {
                ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
            }
        };
        let (b, g, r) = (un(p[0]), un(p[1]), un(p[2]));
        p[0] = r;
        p[1] = g;
        p[2] = b;
        p[3] = a;
    }
}

fn encode_png(dest: &Path, w: u32, h: u32, rgba: &[u8]) -> bool {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let Ok(mut writer) = enc.write_header() else {
            return false;
        };
        if writer.write_image_data(rgba).is_err() {
            return false;
        }
    }
    if let Some(dir) = dest.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(dest, out).is_ok()
}

#[cfg(windows)]
pub fn utc_offset_minutes() -> i32 {
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};

    let mut tz = TIME_ZONE_INFORMATION::default();
    let id = unsafe { GetTimeZoneInformation(&mut tz) };
    let extra = match id {
        1 => tz.StandardBias,
        2 => tz.DaylightBias,
        _ => 0,
    };
    -(tz.Bias + extra)
}

#[cfg(not(windows))]
pub fn utc_offset_minutes() -> i32 {
    0
}

/// Open a file with its default app. The caller has already refused types that
/// can run code (see `files::runs_code`).
#[cfg(windows)]
pub fn open(path: &Path) -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, PCWSTR, w};

    // SAFETY: all string arguments are valid wide strings for the call.
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(path.as_os_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    r.0 as isize > 32
}

#[cfg(not(windows))]
pub fn open(_path: &Path) -> bool {
    false
}

const MAX_URL_CHARS: usize = 8192;

pub fn checked_web_url(raw: &str) -> Option<String> {
    let url = raw.trim();
    if url.is_empty() || url.chars().count() > MAX_URL_CHARS {
        return None;
    }
    if url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return None;
    }
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    (!host.is_empty()).then(|| url.to_string())
}

#[cfg(windows)]
pub fn open_url(url: &str) -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, PCWSTR, w};

    if checked_web_url(url).is_none() {
        return false;
    }
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    r.0 as isize > 32
}

#[cfg(not(windows))]
pub fn open_url(_url: &str) -> bool {
    false
}

/// Open the Windows "Allowed apps" page of the firewall settings. The target is
/// fixed here: nothing the page sends is ever part of the command.
#[cfg(windows)]
pub fn open_firewall_settings() -> bool {
    std::process::Command::new("control.exe")
        .args([
            "/name",
            "Microsoft.WindowsFirewall",
            "/page",
            "pageConfigureApps",
        ])
        .spawn()
        .is_ok()
}

#[cfg(not(windows))]
pub fn open_firewall_settings() -> bool {
    false
}

/// Show a file selected in an Explorer window.
#[cfg(windows)]
pub fn reveal(path: &Path) -> bool {
    use std::os::windows::process::CommandExt;

    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .is_ok()
}

#[cfg(not(windows))]
pub fn reveal(_path: &Path) -> bool {
    false
}

/// Tag a received file as coming from the network, so Windows warns before it
/// runs (Mark of the Web). Best effort: it only works on NTFS.
pub fn mark_from_network(path: &Path) {
    let mut ads = path.as_os_str().to_owned();
    ads.push(":Zone.Identifier");
    let _ = std::fs::write(ads, "[ZoneTransfer]\r\nZoneId=3\r\n");
}

/// Ask for a folder with the Windows folder picker, starting in `start`.
/// None means the person cancelled.
#[cfg(windows)]
pub fn pick_folder(start: &Path) -> Result<Option<std::path::PathBuf>, String> {
    use windows::Win32::Foundation::ERROR_CANCELLED;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::core::{HRESULT, HSTRING, w};

    // SAFETY: COM is initialised on this thread for the dialog's lifetime and
    // released at the end; every pointer comes from the COM calls themselves.
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| -> Result<Option<std::path::PathBuf>, String> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                    .map_err(|e| e.to_string())?;
            let opts = dialog.GetOptions().map_err(|e| e.to_string())?;
            dialog
                .SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                .map_err(|e| e.to_string())?;
            dialog
                .SetTitle(w!("Save received files in"))
                .map_err(|e| e.to_string())?;
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                &HSTRING::from(start.as_os_str()),
                None,
            ) {
                let _ = dialog.SetFolder(&item);
            }
            if let Err(e) = dialog.Show(None) {
                if e.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                    return Ok(None);
                }
                return Err(e.to_string());
            }
            let item = dialog.GetResult().map_err(|e| e.to_string())?;
            let name = item
                .GetDisplayName(SIGDN_FILESYSPATH)
                .map_err(|e| e.to_string())?;
            let path = name.to_string().map_err(|e| e.to_string());
            CoTaskMemFree(Some(name.0 as *const core::ffi::c_void));
            path.map(|p| Some(std::path::PathBuf::from(p)))
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(windows))]
pub fn pick_folder(_start: &Path) -> Result<Option<std::path::PathBuf>, String> {
    Err("The folder picker needs Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplied_bgra_becomes_straight_rgba() {
        // Half-transparent red, premultiplied: B=0, G=0, R=128, A=128.
        let mut px = [0u8, 0, 128, 128];
        to_rgba(&mut px);
        assert_eq!(px, [255, 0, 0, 128]);
        // Opaque stays as it is, just reordered.
        let mut px = [10u8, 20, 30, 255];
        to_rgba(&mut px);
        assert_eq!(px, [30, 20, 10, 255]);
        // A bitmap without any alpha is treated as opaque.
        let mut px = [1u8, 2, 3, 0, 4, 5, 6, 0];
        to_rgba(&mut px);
        assert_eq!(px, [3, 2, 1, 255, 6, 5, 4, 255]);
    }

    #[cfg(windows)]
    #[test]
    fn the_shell_makes_a_thumbnail_of_an_image() {
        let dir = std::env::temp_dir().join(format!("sharebhai-thumb-{}", std::process::id()));
        let src = dir.join("src.png");
        let px: Vec<u8> = (0..64 * 64)
            .flat_map(|i| [(i % 255) as u8, 80, 200, 255])
            .collect();
        assert!(encode_png(&src, 64, 64, &px));
        let dest = dir.join("out").join("t.png");
        assert!(thumbnail(&src, &dest), "the shell returned no thumbnail");
        assert_eq!(&std::fs::read(&dest).unwrap()[1..4], b"PNG");
        // A file the shell cannot picture gives none, without failing.
        let text = dir.join("a.zzz");
        std::fs::write(&text, "x").unwrap();
        assert!(!thumbnail(&text, &dir.join("none.png")));
    }

    #[test]
    fn writes_a_png() {
        let dir = std::env::temp_dir().join(format!("sharebhai-shell-{}", std::process::id()));
        let dest = dir.join("t.png");
        assert!(encode_png(&dest, 2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]));
        assert_eq!(&std::fs::read(&dest).unwrap()[1..4], b"PNG");
    }

    #[test]
    fn only_clean_http_and_https_addresses_pass() {
        for ok in [
            "http://example.com",
            "https://example.com/a/b?c=1&d=2#e",
            "HTTPS://Example.com:8443/path",
            "  https://example.com/x  ",
            "http://192.168.1.4:8787/",
            "https://example.com/caf\u{e9}",
        ] {
            assert_eq!(checked_web_url(ok).as_deref(), Some(ok.trim()), "{ok:?}");
        }
        for bad in [
            "",
            "   ",
            "example.com",
            "//example.com",
            "javascript:alert(1)",
            "JaVaScRiPt://x",
            "file:///C:/Windows/System32/calc.exe",
            "data:text/html,hi",
            "ftp://example.com",
            "mailto:a@b.c",
            "ms-settings:network",
            "http:example.com",
            "http://",
            "http:///x",
            "https://?a=1",
            "http://exa mple.com",
            "http://example.com/a b",
            "http://example.com/\u{0}",
            "http://example.com/\u{7}",
            "http://example.com/\r\nx",
            "http://example.com/a\u{85}b",
            "http://exa\\mple.com",
        ] {
            assert_eq!(checked_web_url(bad), None, "{bad:?}");
        }
        assert_eq!(
            checked_web_url(&format!("https://example.com/{}", "a".repeat(9000))),
            None,
            "an address of that length is not a link"
        );
    }
}
