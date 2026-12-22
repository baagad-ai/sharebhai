use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::{ABM_NEW, APPBARDATA, SHAppBarMessage};

const ABN_FULLSCREENAPP: usize = 2;

pub fn register(hwnd: HWND, callback: u32) -> bool {
    let mut bar = APPBARDATA {
        cbSize: std::mem::size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uCallbackMessage: callback,
        ..Default::default()
    };
    // SAFETY: bar is a local that lives across the call.
    unsafe { SHAppBarMessage(ABM_NEW, &mut bar) != 0 }
}

pub fn fullscreen_entered(code: usize, lparam: isize) -> Option<bool> {
    (code == ABN_FULLSCREENAPP).then_some(lparam != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_screen_app_hides_the_island_and_leaving_shows_it() {
        assert_eq!(fullscreen_entered(2, 1), Some(true));
        assert_eq!(fullscreen_entered(2, 0), Some(false));
    }

    #[test]
    fn other_appbar_notices_are_ignored() {
        assert_eq!(fullscreen_entered(1, 1), None);
    }
}
