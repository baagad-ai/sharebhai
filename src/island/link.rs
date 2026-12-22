use serde::Serialize;
use url::Url;

use super::input::{is_js_space, js_trim};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LinkParts {
    pub host: String,
    pub rest: String,
}

pub fn is_link(text: &str) -> bool {
    let t = js_trim(text);
    let after = ["https://", "http://"].iter().find_map(|scheme| {
        t.get(..scheme.len())
            .filter(|head| head.eq_ignore_ascii_case(scheme))
            .map(|_| &t[scheme.len()..])
    });
    after.is_some_and(|rest| !rest.is_empty() && !rest.chars().any(is_js_space))
}

pub fn link_parts(text: &str) -> LinkParts {
    let t = js_trim(text);
    let whole = || LinkParts {
        host: t.to_string(),
        rest: String::new(),
    };
    if !is_link(t) {
        return whole();
    }
    let Ok(url) = Url::parse(t) else {
        return whole();
    };
    let Some(name) = url.host_str() else {
        return whole();
    };
    let mut host = name.to_string();
    if let Some(port) = url.port() {
        host = format!("{host}:{port}");
    }
    if host.len() >= 4 && host[..4].eq_ignore_ascii_case("www.") {
        host.drain(..4);
    }
    let mut rest = String::new();
    if url.path() != "/" {
        rest.push_str(url.path());
    }
    if let Some(query) = url.query().filter(|q| !q.is_empty()) {
        rest.push('?');
        rest.push_str(query);
    }
    if let Some(fragment) = url.fragment().filter(|f| !f.is_empty()) {
        rest.push('#');
        rest.push_str(fragment);
    }
    LinkParts { host, rest }
}
