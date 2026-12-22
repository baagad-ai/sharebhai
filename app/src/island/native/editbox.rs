use std::sync::atomic::{AtomicIsize, Ordering};

use phone_share::island::modes::StripField;
use sharebhai_glass::tokens::{Color, ICON_SM, RAISED, SHELL, SPACE_2, SPACE_3, TEXT, TYPE_BODY};
use sharebhai_glass::{LogicalRect, StripHit, StripTarget};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DeleteObject, FF_DONTCARE, FW_NORMAL, HBRUSH, HFONT, OUT_DEFAULT_PRECIS, VARIABLE_PITCH,
};
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::UI::Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DestroyWindow, ES_AUTOHSCROLL, GWLP_WNDPROC,
    GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, HWND_TOPMOST, IsWindow,
    PostMessageW, SW_SHOW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WM_CHAR, WM_KEYDOWN, WM_KILLFOCUS,
    WM_SETFONT, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, w};

pub const KEY_ENTER: usize = 1;
pub const KEY_ESCAPE: usize = 2;
pub const KEY_BLUR: usize = 3;

const MESSAGE_FONT: &str = "Segoe UI Variable Text";
const KBD_ROOM: f64 = 28.0;

static ORIGINAL: AtomicIsize = AtomicIsize::new(0);
static NOTIFY: AtomicIsize = AtomicIsize::new(0);

pub fn field_rect(target: &StripTarget, hits: &[StripHit]) -> Option<LogicalRect> {
    hits.iter()
        .rev()
        .find(|h| &h.target == target)
        .map(|h| h.rect)
}

pub fn text_rect(field: StripField, rect: LogicalRect) -> LogicalRect {
    let left = match field {
        StripField::Search => SPACE_3 + ICON_SM + SPACE_2,
        StripField::Composer => SPACE_3,
    };
    let right = match field {
        StripField::Search => SPACE_3 + KBD_ROOM,
        StripField::Composer => SPACE_3,
    };
    let top = rect.y0 + (rect.height() - TYPE_BODY.line) / 2.0;
    LogicalRect::new(rect.x0 + left, top, rect.x1 - right, top + TYPE_BODY.line)
}

pub fn target_for(field: StripField) -> StripTarget {
    match field {
        StripField::Search => StripTarget::Search,
        StripField::Composer => StripTarget::Composer,
    }
}

pub fn fill() -> Color {
    let (a, under) = (RAISED.a, SHELL);
    let mix =
        |top: u8, below: u8| (f64::from(top) * a + f64::from(below) * (1.0 - a)).round() as u8;
    Color::rgba(
        mix(RAISED.r, under.r),
        mix(RAISED.g, under.g),
        mix(RAISED.b, under.b),
        1.0,
    )
}

pub fn colorref(c: Color) -> COLORREF {
    COLORREF(u32::from(c.r) | u32::from(c.g) << 8 | u32::from(c.b) << 16)
}

pub struct EditBox {
    pub hwnd: HWND,
    pub field: StripField,
    pub previous: HWND,
    font: HFONT,
    pub brush: HBRUSH,
}

impl EditBox {
    pub fn open(
        owner: HWND,
        field: StripField,
        text: &str,
        screen: (i32, i32, i32, i32),
        scale: f64,
    ) -> Option<EditBox> {
        // SAFETY: plain Win32 calls on windows this thread creates.
        unsafe {
            let previous = GetForegroundWindow();
            let (x, y, w, h) = screen;
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("EDIT"),
                PCWSTR::null(),
                WS_POPUP
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                x,
                y,
                w,
                h,
                Some(owner),
                None,
                None,
                None,
            )
            .ok()?;
            let face: Vec<u16> = MESSAGE_FONT.encode_utf16().chain(Some(0)).collect();
            let font = CreateFontW(
                -((TYPE_BODY.size * scale).round() as i32),
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                (VARIABLE_PITCH.0 | FF_DONTCARE.0) as u32,
                PCWSTR(face.as_ptr()),
            );
            let brush = CreateSolidBrush(colorref(fill()));
            SendMessageW(
                hwnd,
                WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
            let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
            let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()));
            NOTIFY.store(owner.0 as isize, Ordering::Relaxed);
            let old = SetWindowLongPtrW(hwnd, GWLP_WNDPROC, subclass as *const () as isize);
            ORIGINAL.store(old, Ordering::Relaxed);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = ShowWindow(hwnd, SW_SHOW);
            let end = text.encode_utf16().count();
            SendMessageW(
                hwnd,
                EM_SETSEL,
                Some(WPARAM(end)),
                Some(LPARAM(end as isize)),
            );
            let _ = SetForegroundWindow(hwnd);
            let _ = SetFocus(Some(hwnd));
            Some(EditBox {
                hwnd,
                field,
                previous,
                font,
                brush,
            })
        }
    }

    pub fn place(&self, screen: (i32, i32, i32, i32)) {
        let (x, y, w, h) = screen;
        // SAFETY: moving our own popup.
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
            );
        }
    }

    pub fn text(&self) -> String {
        // SAFETY: reading the text of our own popup into a buffer sized from its length.
        unsafe {
            let len = GetWindowTextLengthW(self.hwnd).max(0) as usize;
            let mut buf = vec![0u16; len + 1];
            let n = GetWindowTextW(self.hwnd, &mut buf).max(0) as usize;
            String::from_utf16_lossy(&buf[..n])
        }
    }

    pub fn set_text(&self, text: &str) {
        let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        // SAFETY: setting the text of our own popup.
        unsafe {
            let _ = SetWindowTextW(self.hwnd, PCWSTR(wide.as_ptr()));
        }
    }

    pub fn close(self, give_back: bool) {
        // SAFETY: destroying the popup and the GDI objects this struct created.
        unsafe {
            let was_foreground = GetForegroundWindow() == self.hwnd;
            let _ = DestroyWindow(self.hwnd);
            let _ = DeleteObject(self.font.into());
            let _ = DeleteObject(self.brush.into());
            if give_back && was_foreground && IsWindow(Some(self.previous)).as_bool() {
                let _ = SetForegroundWindow(self.previous);
            }
        }
    }
}

pub fn text_color() -> COLORREF {
    colorref(TEXT)
}

unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let notify = |key: usize| {
        let owner = NOTIFY.load(Ordering::Relaxed);
        // SAFETY: posting to the island window by its handle value.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(owner as *mut _)),
                super::WM_EDIT_KEY,
                WPARAM(key),
                LPARAM(0),
            );
        }
    };
    match msg {
        WM_KEYDOWN if wp.0 == usize::from(VK_RETURN.0) => {
            notify(KEY_ENTER);
            return LRESULT(0);
        }
        WM_KEYDOWN if wp.0 == usize::from(VK_ESCAPE.0) => {
            notify(KEY_ESCAPE);
            return LRESULT(0);
        }
        WM_CHAR if wp.0 == 13 || wp.0 == 27 => return LRESULT(0),
        WM_KILLFOCUS => notify(KEY_BLUR),
        _ => {}
    }
    let original = ORIGINAL.load(Ordering::Relaxed);
    // SAFETY: calling the window procedure this popup had before it was subclassed.
    unsafe {
        CallWindowProcW(
            std::mem::transmute::<isize, windows::Win32::UI::WindowsAndMessaging::WNDPROC>(
                original,
            ),
            hwnd,
            msg,
            wp,
            lp,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> LogicalRect {
        LogicalRect::new(100.0, 40.0, 300.0, 76.0)
    }

    #[test]
    fn the_search_text_sits_after_the_icon_and_before_the_slash_key() {
        let t = text_rect(StripField::Search, rect());
        assert_eq!(t.x0, 100.0 + SPACE_3 + ICON_SM + SPACE_2);
        assert_eq!(t.x1, 300.0 - SPACE_3 - KBD_ROOM);
        assert_eq!(t.height(), TYPE_BODY.line);
        assert_eq!(t.y0, 40.0 + (36.0 - TYPE_BODY.line) / 2.0);
    }

    #[test]
    fn the_composer_text_keeps_the_field_padding_on_both_sides() {
        let t = text_rect(StripField::Composer, rect());
        assert_eq!((t.x0, t.x1), (100.0 + SPACE_3, 300.0 - SPACE_3));
    }

    #[test]
    fn the_popup_never_leaves_its_field() {
        for field in [StripField::Search, StripField::Composer] {
            let t = text_rect(field, rect());
            assert!(t.x0 >= rect().x0 && t.x1 <= rect().x1);
            assert!(t.y0 >= rect().y0 && t.y1 <= rect().y1);
        }
    }

    #[test]
    fn the_fill_is_opaque() {
        assert_eq!(fill().a, 1.0);
    }

    #[test]
    fn a_colour_converts_to_a_colorref_in_bgr_order() {
        assert_eq!(colorref(Color::rgba(1, 2, 3, 1.0)).0, 0x0003_0201);
    }
}
