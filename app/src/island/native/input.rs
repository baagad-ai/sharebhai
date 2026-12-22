use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Mutex, OnceLock};

use phone_share::island::{Shape, drag_zone};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
    RIDEV_INPUTSINK, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetMessageW, HMENU,
    HWND_MESSAGE, MSG, PostMessageW, RI_MOUSE_LEFT_BUTTON_DOWN, RI_MOUSE_LEFT_BUTTON_UP,
    RegisterClassExW, TranslateMessage, WM_INPUT, WNDCLASSEXW,
};
use windows::core::{PCWSTR, w};

#[derive(Clone, Debug, Default)]
pub struct Zone {
    pub shape: Shape,
    pub origin: (i32, i32),
    pub scale: f64,
    pub css_width: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pointer {
    pub down: bool,
    pub armed: bool,
}

pub fn should_arm(down: bool, cursor: (i32, i32), zone: &Zone) -> bool {
    if !down || zone.scale <= 0.0 {
        return false;
    }
    let css = (
        f64::from(cursor.0 - zone.origin.0) / zone.scale,
        f64::from(cursor.1 - zone.origin.1) / zone.scale,
    );
    drag_zone(css, &zone.shape, zone.css_width)
}

pub fn next(p: Pointer, flags: u32, cursor: (i32, i32), zone: &Zone) -> Pointer {
    let mut down = p.down;
    if flags & RI_MOUSE_LEFT_BUTTON_DOWN != 0 {
        down = true;
    }
    if flags & RI_MOUSE_LEFT_BUTTON_UP != 0 {
        down = false;
    }
    Pointer {
        down,
        armed: should_arm(down, cursor, zone),
    }
}

static ZONE: OnceLock<Mutex<Zone>> = OnceLock::new();
static TARGET: AtomicIsize = AtomicIsize::new(0);
static SUSPENDED: AtomicBool = AtomicBool::new(false);
static ARM_MESSAGE: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static POINTER: std::cell::Cell<Pointer> = const { std::cell::Cell::new(Pointer { down: false, armed: false }) };
}

pub fn set_zone(zone: Zone) {
    *ZONE
        .get_or_init(|| Mutex::new(Zone::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = zone;
}

pub fn suspend(on: bool) {
    SUSPENDED.store(on, Ordering::Relaxed);
}

pub fn start(target: HWND, arm_message: u32) {
    TARGET.store(target.0 as isize, Ordering::Relaxed);
    ARM_MESSAGE.store(arm_message as isize, Ordering::Relaxed);
    let _ = std::thread::Builder::new()
        .name("island-input".into())
        .spawn(thread_main);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_INPUT {
        let mut raw = std::mem::MaybeUninit::<RAWINPUT>::zeroed();
        let mut size = std::mem::size_of::<RAWINPUT>() as u32;
        // SAFETY: raw is a zeroed RAWINPUT of the size passed; the handle comes straight from WM_INPUT.
        let got = unsafe {
            GetRawInputData(
                HRAWINPUT(lp.0 as _),
                RID_INPUT,
                Some(raw.as_mut_ptr() as *mut _),
                &mut size,
                std::mem::size_of::<RAWINPUTHEADER>() as u32,
            )
        };
        if got != u32::MAX && !SUSPENDED.load(Ordering::Relaxed) {
            // SAFETY: GetRawInputData filled the structure.
            let raw = unsafe { raw.assume_init() };
            if raw.header.dwType == RIM_TYPEMOUSE.0 {
                // SAFETY: dwType says the mouse member of the union is the live one.
                let flags = unsafe { raw.data.mouse.Anonymous.Anonymous.usButtonFlags } as u32;
                report(flags);
            }
        }
    }
    // SAFETY: forwards the original arguments; DefWindowProc frees the sinked input.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn report(flags: u32) {
    let before = POINTER.with(|p| p.get());
    if !before.down && flags & RI_MOUSE_LEFT_BUTTON_DOWN == 0 {
        return;
    }
    let mut pt = POINT::default();
    // SAFETY: pt is a local.
    let _ = unsafe { GetCursorPos(&mut pt) };
    let zone = ZONE
        .get_or_init(|| Mutex::new(Zone::default()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let after = next(before, flags, (pt.x, pt.y), &zone);
    POINTER.with(|p| p.set(after));
    if after.armed != before.armed {
        // SAFETY: posting to the island window by its handle value.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(TARGET.load(Ordering::Relaxed) as *mut _)),
                ARM_MESSAGE.load(Ordering::Relaxed) as u32,
                WPARAM(usize::from(after.armed)),
                LPARAM(0),
            );
        }
    }
}

fn thread_main() {
    let name = [
        b'S', b'h', b'a', b'r', b'e', b'b', b'h', b'a', b'i', b'I', b'n', b'p', b'u', b't', 0u8,
    ]
    .map(u16::from);
    // SAFETY: a message-only window owned by this thread; the registration names it.
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: inst,
            lpszClassName: PCWSTR(name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let Ok(hwnd) = CreateWindowExW(
            Default::default(),
            PCWSTR(name.as_ptr()),
            w!(""),
            Default::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None::<HMENU>,
            Some(inst),
            None,
        ) else {
            return;
        };
        let dev = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        if RegisterRawInputDevices(&[dev], std::mem::size_of::<RAWINPUTDEVICE>() as u32).is_err() {
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> Zone {
        Zone {
            shape: Shape {
                x: 216.0,
                y: 30.0,
                w: 400.0,
                h: 48.0,
                mode: "rest".into(),
                targets: Vec::new(),
            },
            origin: (500, 0),
            scale: 1.5,
            css_width: 832.0,
        }
    }

    #[test]
    fn a_held_button_inside_the_halo_arms() {
        let z = zone();
        let near = (500 + (216.0 * 1.5) as i32 - 60, 60);
        let p = next(Pointer::default(), RI_MOUSE_LEFT_BUTTON_DOWN, near, &z);
        assert!(p.down && p.armed);
    }

    #[test]
    fn a_held_button_far_away_does_not_arm() {
        let p = next(
            Pointer::default(),
            RI_MOUSE_LEFT_BUTTON_DOWN,
            (0, 900),
            &zone(),
        );
        assert!(p.down && !p.armed);
    }

    #[test]
    fn releasing_the_button_disarms() {
        let z = zone();
        let near = (500 + 400, 40);
        let held = next(Pointer::default(), RI_MOUSE_LEFT_BUTTON_DOWN, near, &z);
        assert!(held.armed);
        let up = next(held, RI_MOUSE_LEFT_BUTTON_UP, near, &z);
        assert_eq!(
            up,
            Pointer {
                down: false,
                armed: false
            }
        );
    }

    #[test]
    fn moving_with_no_button_never_arms() {
        let p = next(Pointer::default(), 0, (500 + 400, 40), &zone());
        assert!(!p.armed);
    }
}
