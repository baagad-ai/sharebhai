use serde::Deserialize;
use sharebhai_island_model::{LeaveTo, WebSurface};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebEvent {
    Ready,
    Leave(LeaveTo),
    Open(WebSurface),
}

pub type WebSink = Box<dyn Fn(WebEvent) + Send + Sync>;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum WebBody {
    Ready,
    Leave { to: LeaveTo },
    Open { surface: WebSurface },
}

impl From<WebBody> for WebEvent {
    fn from(body: WebBody) -> Self {
        match body {
            WebBody::Ready => WebEvent::Ready,
            WebBody::Leave { to } => WebEvent::Leave(to),
            WebBody::Open { surface } => WebEvent::Open(surface),
        }
    }
}
