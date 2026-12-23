//! The one window outside the island: shown when sharebhai cannot start.
//! The page is bundled in the binary and served through its own protocol, so
//! nothing is loaded from a data: address or from the network.

use std::io::ErrorKind;
use std::sync::Mutex;

use tauri::http::Response;
use tauri::{Runtime, UriSchemeContext};

pub const PROTOCOL: &str = "sbstart";
pub const TITLE: &str = "sharebhai could not start";

const PAGE: &str = include_str!("start_error.html");
const TOKENS: &str = include_str!("../../web/src/ui/tokens.css");
const CLOSE_PATH: &str = "/close";
const PAGE_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:";
const WAIT_THEN_RETRY: &str = "Close sharebhai if it is already open, then open it again.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartError {
    PortsBusy { first: u16, last: u16 },
    PortsBlocked { first: u16, last: u16 },
    Other(String),
}

static SHOWN: Mutex<Option<StartError>> = Mutex::new(None);

impl StartError {
    pub fn from_bind(e: &std::io::Error, first: u16, last: u16) -> StartError {
        match e.kind() {
            ErrorKind::AddrInUse => StartError::PortsBusy { first, last },
            ErrorKind::PermissionDenied => StartError::PortsBlocked { first, last },
            _ => StartError::Other(format!("sharebhai could not open a port: {e}.")),
        }
    }

    pub fn lines(&self) -> (String, String) {
        match self {
            StartError::PortsBusy { first, last } => (
                format!("Ports {first} to {last} are all in use."),
                format!(
                    "Close any other program using ports {first} to {last}, then open sharebhai again."
                ),
            ),
            StartError::PortsBlocked { first, last } => (
                format!("Windows did not let sharebhai use ports {first} to {last}."),
                "A security program may be blocking it. Allow sharebhai, then open it again."
                    .to_string(),
            ),
            StartError::Other(why) => (why.clone(), WAIT_THEN_RETRY.to_string()),
        }
    }

    pub fn page(&self) -> String {
        let (first, second) = self.lines();
        PAGE.replace("{{TOKENS}}", TOKENS)
            .replace("{{FIRST}}", &escape(&first))
            .replace("{{SECOND}}", &escape(&second))
    }

    pub fn remember(&self) {
        *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(self.clone());
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn respond<R: Runtime>(
    ctx: UriSchemeContext<'_, R>,
    request: tauri::http::Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    if request.uri().path() == CLOSE_PATH {
        ctx.app_handle().exit(0);
        return Response::builder()
            .status(204)
            .body(Vec::new())
            .unwrap_or_default();
    }
    let page = SHOWN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(StartError::page)
        .unwrap_or_default();
    Response::builder()
        .header("Content-Type", "text/html; charset=utf-8")
        .header("Content-Security-Policy", PAGE_POLICY)
        .header("Cache-Control", "no-store")
        .body(page.into_bytes())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn every_port_in_use_says_so_with_the_canvas_words() {
        let e = StartError::from_bind(&Error::from(ErrorKind::AddrInUse), 8787, 8800);
        assert_eq!(
            e.lines(),
            (
                "Ports 8787 to 8800 are all in use.".to_string(),
                "Close any other program using ports 8787 to 8800, then open sharebhai again."
                    .to_string()
            )
        );
    }

    #[test]
    fn a_moved_port_range_is_named_as_it_is() {
        let e = StartError::from_bind(&Error::from(ErrorKind::AddrInUse), 9887, 9900);
        assert_eq!(e.lines().0, "Ports 9887 to 9900 are all in use.");
    }

    #[test]
    fn other_causes_keep_their_reason_in_plain_words() {
        let denied = StartError::from_bind(&Error::from(ErrorKind::PermissionDenied), 8787, 8800);
        assert_eq!(
            denied.lines().0,
            "Windows did not let sharebhai use ports 8787 to 8800."
        );
        let odd = StartError::from_bind(&Error::other("the network stack is down"), 8787, 8800);
        let (first, second) = odd.lines();
        assert_eq!(
            first,
            "sharebhai could not open a port: the network stack is down."
        );
        assert_eq!(
            second,
            "Close sharebhai if it is already open, then open it again."
        );
        let from_island = StartError::Other("The island window could not open.".into());
        assert_eq!(from_island.lines().0, "The island window could not open.");
    }

    #[test]
    fn the_page_has_the_brand_pieces_and_no_remote_content() {
        let page = StartError::PortsBusy {
            first: 8787,
            last: 8800,
        }
        .page();
        for needed in [
            "sharebhai could not start",
            "Ports 8787 to 8800 are all in use.",
            "Close any other program using ports 8787 to 8800, then open sharebhai again.",
            "aria-label=\"sharebhai\"",
            "aria-label=\"Bhai, Worried\"",
            "rotate(-14 13 11.5)",
            "--sb-glass-button:",
            "href=\"/close\"",
            ">Close</a>",
        ] {
            assert!(page.contains(needed), "missing {needed}");
        }
        assert!(!page.contains("{{"), "a placeholder was left behind");
        assert!(!page.contains("http://") && !page.contains("https://"));
        assert!(!page.contains("<script"));
    }

    #[test]
    fn the_title_row_and_the_native_title_say_what_the_board_says() {
        assert_eq!(TITLE, "sharebhai could not start");
        let page = StartError::Other("x".into()).page();
        assert!(page.contains("<title>sharebhai could not start</title>"));
        let mark = page.find("aria-label=\"sharebhai\"").unwrap();
        let title = page
            .find("<span class=\"title\">sharebhai could not start</span>")
            .unwrap();
        let face = page.find("aria-label=\"Bhai, Worried\"").unwrap();
        assert!(mark < title && title < face);
    }

    #[test]
    fn a_reason_cannot_add_markup_to_the_page() {
        let page = StartError::Other("<script>alert(1)</script> & \"x\"".into()).page();
        assert!(!page.contains("<script>alert"));
        assert!(page.contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;x&quot;"));
    }
}
