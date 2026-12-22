use serde::{Deserialize, Serialize};
use sharebhai_island_model::{LeaveTo, StripFilter, StripTab, WebSurface};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Rest,
    Peek,
    Strip,
    Panel,
    Drop,
    Pick,
    Setup,
    Opening(WebSurface),
    OpeningFailed(WebSurface),
    Web(WebSurface),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Peek {
    Item { item_id: u64 },
    Pair { request_id: String },
    Notice { id: u64, text: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Action {
    HoverOpen,
    HoverClose,
    Escape,
    Toggle,
    OpenPanel,
    Peek { peek: Peek },
    PeekTimeout,
    Dismiss,
    Hold { held: bool },
    DragEnter,
    DragLeave,
    PickOpen,
    PickClose,
    SetupOpen,
    SetupClose,
    OpenWeb { surface: WebSurface },
    WebReady,
    WebLeave { to: LeaveTo },
    WebFailed,
    StripTab { tab: StripTab },
    StripFilter { filter: StripFilter },
    StripScroll { x: u32 },
    EditOpen { field: StripField },
    EditClose,
    EditDraft { text: String },
    EditSubmit { text: String },
    DraftSent,
    ClearSearch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StripField {
    Search,
    Composer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StripUi {
    pub tab: StripTab,
    pub filter: StripFilter,
    pub query: String,
    pub draft: String,
    pub scroll_x: u32,
    pub edit: Option<StripField>,
}

impl Default for StripUi {
    fn default() -> Self {
        StripUi {
            tab: StripTab::Recent,
            filter: StripFilter::All,
            query: String::new(),
            draft: String::new(),
            scroll_x: 0,
            edit: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IslandState {
    pub mode: Mode,
    pub peek: Option<Peek>,
    pub held: bool,
    #[serde(skip)]
    pub strip: StripUi,
}

impl Default for IslandState {
    fn default() -> Self {
        IslandState {
            mode: Mode::Rest,
            peek: None,
            held: false,
            strip: StripUi::default(),
        }
    }
}

fn rest() -> IslandState {
    IslandState::default()
}

fn with_mode(mode: Mode) -> IslandState {
    IslandState {
        mode,
        peek: None,
        held: false,
        strip: StripUi::default(),
    }
}

fn is_web(mode: &Mode) -> bool {
    matches!(
        mode,
        Mode::Opening(_) | Mode::OpeningFailed(_) | Mode::Web(_)
    )
}

pub fn reduce(s: &IslandState, a: &Action) -> IslandState {
    let mut next = match strip_action(s, a) {
        Some(n) => n,
        None => {
            let mut n = reduce_mode(s, a);
            n.strip = s.strip.clone();
            n
        }
    };
    if next.mode != Mode::Strip {
        next.strip.edit = None;
        next.strip.scroll_x = 0;
    }
    next
}

fn strip_action(s: &IslandState, a: &Action) -> Option<IslandState> {
    if s.mode != Mode::Strip {
        return None;
    }
    let mut n = s.clone();
    let u = &mut n.strip;
    match a {
        Action::StripTab { tab } => {
            u.tab = *tab;
            u.scroll_x = 0;
        }
        Action::StripFilter { filter } => {
            u.filter = *filter;
            u.scroll_x = 0;
        }
        Action::StripScroll { x } => u.scroll_x = *x,
        Action::EditOpen { field } => u.edit = Some(*field),
        Action::EditClose => u.edit = None,
        Action::EditDraft { text } => match u.edit {
            Some(StripField::Composer) => u.draft = text.clone(),
            Some(StripField::Search) => {}
            None => return None,
        },
        Action::EditSubmit { text } => match u.edit {
            Some(StripField::Search) => {
                u.query = text.clone();
                u.scroll_x = 0;
                u.edit = None;
            }
            Some(StripField::Composer) => u.draft = text.clone(),
            None => return None,
        },
        Action::DraftSent => u.draft.clear(),
        Action::ClearSearch => {
            u.query.clear();
            u.scroll_x = 0;
        }
        _ => return None,
    }
    Some(n)
}

fn reduce_mode(s: &IslandState, a: &Action) -> IslandState {
    let same = || s.clone();
    match a {
        Action::HoverOpen => match s.mode {
            Mode::Rest => IslandState {
                mode: Mode::Strip,
                ..same()
            },
            _ => same(),
        },
        Action::HoverClose => match s.mode {
            Mode::Strip => rest(),
            _ => same(),
        },
        Action::Escape => match s.mode {
            Mode::Pick | Mode::Rest => same(),
            Mode::Panel => IslandState {
                mode: Mode::Strip,
                ..same()
            },
            Mode::Web(_) => same(),
            _ => rest(),
        },
        Action::Toggle => match s.mode {
            Mode::Strip | Mode::Panel => rest(),
            ref m if is_web(m) => rest(),
            _ => with_mode(Mode::Strip),
        },
        Action::OpenPanel => with_mode(Mode::Panel),
        Action::Peek { peek } => {
            let pair_waiting = matches!(s.peek, Some(Peek::Pair { .. }));
            let incoming_pair = matches!(peek, Peek::Pair { .. });
            if s.mode == Mode::Peek && pair_waiting && !incoming_pair {
                return same();
            }
            match s.mode {
                Mode::Rest | Mode::Peek => IslandState {
                    mode: Mode::Peek,
                    peek: Some(peek.clone()),
                    ..same()
                },
                _ => same(),
            }
        }
        Action::PeekTimeout => {
            if s.mode == Mode::Peek && !s.held {
                rest()
            } else {
                same()
            }
        }
        Action::Dismiss => match s.mode {
            Mode::Peek => rest(),
            _ => same(),
        },
        Action::Hold { held } => match s.mode {
            Mode::Peek => IslandState {
                held: *held,
                ..same()
            },
            _ => same(),
        },
        Action::DragEnter => with_mode(Mode::Drop),
        Action::DragLeave => match s.mode {
            Mode::Drop => rest(),
            _ => same(),
        },
        Action::PickOpen => with_mode(Mode::Pick),
        Action::PickClose => match s.mode {
            Mode::Pick => rest(),
            _ => same(),
        },
        Action::SetupOpen => match s.mode {
            Mode::Pick => same(),
            _ => with_mode(Mode::Setup),
        },
        Action::SetupClose => match s.mode {
            Mode::Setup => rest(),
            _ => same(),
        },
        Action::OpenWeb { surface } => match s.mode {
            Mode::Pick => same(),
            Mode::Web(_) => with_mode(Mode::Web(*surface)),
            _ => with_mode(Mode::Opening(*surface)),
        },
        Action::WebReady => match s.mode {
            Mode::Opening(surface) => with_mode(Mode::Web(surface)),
            _ => same(),
        },
        Action::WebLeave { to } if is_web(&s.mode) => match to {
            LeaveTo::Strip => with_mode(Mode::Strip),
            LeaveTo::Rest => rest(),
        },
        Action::WebLeave { .. } => same(),
        Action::WebFailed => match s.mode {
            Mode::Opening(surface) => with_mode(Mode::OpeningFailed(surface)),
            _ => same(),
        },
        Action::StripTab { .. }
        | Action::StripFilter { .. }
        | Action::StripScroll { .. }
        | Action::EditOpen { .. }
        | Action::EditClose
        | Action::EditDraft { .. }
        | Action::EditSubmit { .. }
        | Action::DraftSent
        | Action::ClearSearch => same(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::island::cases::{arg, out, run};

    fn go(state: IslandState, actions: &[Action]) -> IslandState {
        actions.iter().fold(state, |s, a| reduce(&s, a))
    }

    #[test]
    fn shared_cases() {
        let n = run(
            include_str!("../../fixtures/island-logic/modes.json"),
            |f, a| match f {
                "run" => out(go(arg(a, 0), &arg::<Vec<Action>>(a, 1))),
                other => panic!("no Rust adapter for {other}"),
            },
        );
        assert_eq!(n, 40);
    }

    fn strip() -> IslandState {
        go(IslandState::default(), &[Action::HoverOpen])
    }

    #[test]
    fn tab_and_filter_reset_the_scroll() {
        let s = go(
            strip(),
            &[
                Action::StripScroll { x: 300 },
                Action::StripTab {
                    tab: StripTab::Pinned,
                },
            ],
        );
        assert_eq!(s.strip.tab, StripTab::Pinned);
        assert_eq!(s.strip.scroll_x, 0);
        let s = go(
            s,
            &[
                Action::StripScroll { x: 90 },
                Action::StripFilter {
                    filter: StripFilter::Media,
                },
            ],
        );
        assert_eq!(s.strip.filter, StripFilter::Media);
        assert_eq!(s.strip.scroll_x, 0);
    }

    #[test]
    fn strip_actions_do_nothing_outside_the_strip() {
        let s = reduce(
            &IslandState::default(),
            &Action::StripTab {
                tab: StripTab::Pinned,
            },
        );
        assert_eq!(s, IslandState::default());
    }

    #[test]
    fn opening_and_closing_a_field_keeps_the_draft() {
        let s = go(
            strip(),
            &[
                Action::EditOpen {
                    field: StripField::Composer,
                },
                Action::EditDraft {
                    text: "hello".into(),
                },
                Action::EditClose,
            ],
        );
        assert_eq!(s.strip.edit, None);
        assert_eq!(s.strip.draft, "hello");
    }

    #[test]
    fn submitting_search_sets_the_query_and_closes_the_box() {
        let s = go(
            strip(),
            &[
                Action::StripScroll { x: 50 },
                Action::EditOpen {
                    field: StripField::Search,
                },
                Action::EditSubmit { text: "pdf".into() },
            ],
        );
        assert_eq!(s.strip.query, "pdf");
        assert_eq!(s.strip.edit, None);
        assert_eq!(s.strip.scroll_x, 0);
    }

    #[test]
    fn submitting_the_composer_keeps_the_box_open_until_the_send_lands() {
        let s = go(
            strip(),
            &[
                Action::EditOpen {
                    field: StripField::Composer,
                },
                Action::EditSubmit { text: "hi".into() },
            ],
        );
        assert_eq!(s.strip.edit, Some(StripField::Composer));
        assert_eq!(s.strip.draft, "hi");
        let s = reduce(&s, &Action::DraftSent);
        assert_eq!(s.strip.draft, "");
    }

    #[test]
    fn closing_the_strip_keeps_query_draft_tab_but_not_the_box_or_scroll() {
        let s = go(
            strip(),
            &[
                Action::StripTab {
                    tab: StripTab::Pinned,
                },
                Action::EditOpen {
                    field: StripField::Composer,
                },
                Action::EditDraft {
                    text: "note".into(),
                },
                Action::StripScroll { x: 40 },
                Action::HoverClose,
            ],
        );
        assert_eq!(s.mode, Mode::Rest);
        assert_eq!(s.strip.edit, None);
        assert_eq!(s.strip.scroll_x, 0);
        let s = reduce(&s, &Action::HoverOpen);
        assert_eq!(s.strip.tab, StripTab::Pinned);
        assert_eq!(s.strip.draft, "note");
    }

    #[test]
    fn clearing_the_search_empties_the_query() {
        let s = go(
            strip(),
            &[
                Action::EditOpen {
                    field: StripField::Search,
                },
                Action::EditSubmit { text: "pdf".into() },
                Action::ClearSearch,
            ],
        );
        assert_eq!(s.strip.query, "");
    }

    #[test]
    fn escape_in_a_field_closes_the_box_before_the_strip() {
        let s = go(
            strip(),
            &[Action::EditOpen {
                field: StripField::Search,
            }],
        );
        let s = reduce(&s, &Action::EditClose);
        assert_eq!(s.mode, Mode::Strip);
    }

    #[test]
    fn a_surface_opens_into_opening_then_web() {
        let s = go(
            IslandState::default(),
            &[Action::OpenWeb {
                surface: WebSurface::Panel,
            }],
        );
        assert_eq!(s.mode, Mode::Opening(WebSurface::Panel));
        let s = reduce(&s, &Action::WebReady);
        assert_eq!(s.mode, Mode::Web(WebSurface::Panel));
    }

    #[test]
    fn opening_another_surface_while_live_stays_live() {
        let s = go(
            IslandState::default(),
            &[
                Action::OpenWeb {
                    surface: WebSurface::Panel,
                },
                Action::WebReady,
                Action::OpenWeb {
                    surface: WebSurface::Look { item_id: 4 },
                },
            ],
        );
        assert_eq!(s.mode, Mode::Web(WebSurface::Look { item_id: 4 }));
    }

    #[test]
    fn a_failed_open_can_be_retried() {
        let s = go(
            IslandState::default(),
            &[
                Action::OpenWeb {
                    surface: WebSurface::Setup,
                },
                Action::WebFailed,
            ],
        );
        assert_eq!(s.mode, Mode::OpeningFailed(WebSurface::Setup));
        let s = reduce(
            &s,
            &Action::OpenWeb {
                surface: WebSurface::Setup,
            },
        );
        assert_eq!(s.mode, Mode::Opening(WebSurface::Setup));
    }

    #[test]
    fn leaving_a_web_surface_returns_to_the_strip_or_rest() {
        let live = go(
            IslandState::default(),
            &[
                Action::OpenWeb {
                    surface: WebSurface::Tour,
                },
                Action::WebReady,
            ],
        );
        assert_eq!(
            reduce(&live, &Action::WebLeave { to: LeaveTo::Strip }).mode,
            Mode::Strip
        );
        assert_eq!(
            reduce(&live, &Action::WebLeave { to: LeaveTo::Rest }).mode,
            Mode::Rest
        );
        let strip = go(IslandState::default(), &[Action::HoverOpen]);
        assert_eq!(
            reduce(&strip, &Action::WebLeave { to: LeaveTo::Rest }),
            strip
        );
    }

    #[test]
    fn the_hotkey_and_escape_close_a_web_surface_that_is_still_opening() {
        let opening = go(
            IslandState::default(),
            &[Action::OpenWeb {
                surface: WebSurface::AddPhone,
            }],
        );
        assert_eq!(reduce(&opening, &Action::Toggle).mode, Mode::Rest);
        assert_eq!(reduce(&opening, &Action::Escape).mode, Mode::Rest);
    }

    #[test]
    fn escape_is_left_to_a_live_web_page_and_the_picker_wins_over_a_new_surface() {
        let live = go(
            IslandState::default(),
            &[
                Action::OpenWeb {
                    surface: WebSurface::Panel,
                },
                Action::WebReady,
            ],
        );
        assert_eq!(reduce(&live, &Action::Escape), live);
        let pick = go(IslandState::default(), &[Action::PickOpen]);
        assert_eq!(
            reduce(
                &pick,
                &Action::OpenWeb {
                    surface: WebSurface::Panel
                }
            ),
            pick
        );
    }

    #[test]
    fn a_web_state_serialises_with_its_surface() {
        let v = out(Mode::Web(WebSurface::Look { item_id: 2 }));
        assert_eq!(v, serde_json::json!({"web": {"kind": "look", "itemId": 2}}));
    }
}
