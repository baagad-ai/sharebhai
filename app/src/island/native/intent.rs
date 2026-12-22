use phone_share::island::modes::StripField;
use phone_share::island::modes::{Action, IslandState, Mode, reduce};
use sharebhai_glass::{ActionId, HitTarget, StripTarget};
use sharebhai_island_model::{CardAction, EmptyAction, WebSurface};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoreCall {
    Approve(String),
    Deny(String),
    CancelTransfer(u64),
    Copy(u64),
    Open(u64),
    Reveal(u64),
    Retry(u64),
    Choose(String),
    CancelPick,
    ChangeFolder,
    FixNetwork,
    ShareAnyway,
    Delete(u64),
    SendText(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Nothing,
    Dispatch(Action),
    Core(CoreCall),
}

pub struct Ctx<'a> {
    pub mode: &'a Mode,
    pub pending: Option<&'a str>,
    pub subject: Option<u64>,
}

pub fn click(target: &HitTarget, c: &Ctx) -> Effect {
    match target {
        HitTarget::Body => match c.mode {
            Mode::Pick | Mode::Drop => Effect::Nothing,
            _ => Effect::Dispatch(Action::Toggle),
        },
        HitTarget::Target(id) => match c.mode {
            Mode::Pick => Effect::Core(CoreCall::Choose(id.clone())),
            _ => Effect::Nothing,
        },
        HitTarget::Action(id) => action(id, c),
    }
}

pub fn strip_click(target: &StripTarget, state: &IslandState) -> Effect {
    let open = |surface| Effect::Dispatch(Action::OpenWeb { surface });
    match target {
        StripTarget::Tab(tab) => Effect::Dispatch(Action::StripTab { tab: *tab }),
        StripTarget::Filter(filter) => Effect::Dispatch(Action::StripFilter { filter: *filter }),
        StripTarget::Search => Effect::Dispatch(Action::EditOpen {
            field: StripField::Search,
        }),
        StripTarget::Composer => Effect::Dispatch(Action::EditOpen {
            field: StripField::Composer,
        }),
        StripTarget::OpenAll => open(WebSurface::Panel),
        StripTarget::AddPhone | StripTarget::Empty(EmptyAction::Pair) => open(WebSurface::AddPhone),
        StripTarget::Empty(EmptyAction::Clear) => Effect::Dispatch(Action::ClearSearch),
        StripTarget::Empty(EmptyAction::All) => Effect::Dispatch(Action::StripFilter {
            filter: sharebhai_island_model::StripFilter::All,
        }),
        StripTarget::Send => {
            let text = state.strip.draft.trim();
            if text.is_empty() {
                Effect::Nothing
            } else {
                Effect::Core(CoreCall::SendText(state.strip.draft.clone()))
            }
        }
        StripTarget::Card { .. } => Effect::Nothing,
        StripTarget::CardAction { item_id, action } => match action {
            CardAction::Copy => Effect::Core(CoreCall::Copy(*item_id)),
            CardAction::View => open(WebSurface::Look { item_id: *item_id }),
            CardAction::Cancel => Effect::Core(CoreCall::CancelTransfer(*item_id)),
            CardAction::Remove => Effect::Core(CoreCall::Delete(*item_id)),
            CardAction::Retry => Effect::Core(CoreCall::Retry(*item_id)),
            CardAction::SendTo | CardAction::More => Effect::Nothing,
        },
        StripTarget::MakePrivate => Effect::Core(CoreCall::FixNetwork),
        StripTarget::ShareAnyway => Effect::Core(CoreCall::ShareAnyway),
    }
}

fn on_subject(c: &Ctx, call: fn(u64) -> CoreCall) -> Effect {
    c.subject
        .map(|id| Effect::Core(call(id)))
        .unwrap_or(Effect::Nothing)
}

fn action(id: &ActionId, c: &Ctx) -> Effect {
    match id {
        ActionId::Allow => c
            .pending
            .map(|p| Effect::Core(CoreCall::Approve(p.to_string())))
            .unwrap_or(Effect::Nothing),
        ActionId::Deny => c
            .pending
            .map(|p| Effect::Core(CoreCall::Deny(p.to_string())))
            .unwrap_or(Effect::Nothing),
        ActionId::CancelTransfer { transfer_id } => {
            Effect::Core(CoreCall::CancelTransfer(*transfer_id))
        }
        ActionId::AddPhone => Effect::Dispatch(Action::OpenWeb {
            surface: WebSurface::AddPhone,
        }),
        ActionId::View { item_id } => Effect::Dispatch(Action::OpenWeb {
            surface: WebSurface::Look { item_id: *item_id },
        }),
        ActionId::GetStarted => Effect::Dispatch(Action::OpenWeb {
            surface: WebSurface::Setup,
        }),
        ActionId::SkipSetup => Effect::Dispatch(Action::SetupClose),
        ActionId::CancelPick => Effect::Core(CoreCall::CancelPick),
        ActionId::Copy => on_subject(c, CoreCall::Copy),
        ActionId::Open => on_subject(c, CoreCall::Open),
        ActionId::ShowInFolder => on_subject(c, CoreCall::Reveal),
        ActionId::Retry => on_subject(c, CoreCall::Retry),
        ActionId::FixNetwork => Effect::Core(CoreCall::FixNetwork),
        ActionId::Choose { target } => Effect::Core(CoreCall::Choose(target.clone())),
        ActionId::ChangeFolder => Effect::Core(CoreCall::ChangeFolder),
    }
}

pub struct Step {
    pub state: IslandState,
    pub open: Option<WebSurface>,
}

pub fn step(state: &IslandState, action: &Action) -> Step {
    let next = reduce(state, action);
    let open = match (&state.mode, &next.mode) {
        (before, Mode::Opening(surface)) if before != &next.mode => Some(*surface),
        _ => None,
    };
    Step { state: next, open }
}

pub fn drop_target(target: Option<&HitTarget>, has_targets: bool) -> DropAim {
    match target {
        Some(HitTarget::Target(id)) => DropAim::Target(id.clone()),
        _ if !has_targets => DropAim::Shelf,
        _ => DropAim::Notice,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropAim {
    Target(String),
    Shelf,
    Notice,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx<'a>(mode: &'a Mode, pending: Option<&'a str>, subject: Option<u64>) -> Ctx<'a> {
        Ctx {
            mode,
            pending,
            subject,
        }
    }

    fn act(id: ActionId, c: &Ctx) -> Effect {
        click(&HitTarget::Action(id), c)
    }

    #[test]
    fn a_click_on_the_capsule_opens_the_strip() {
        assert_eq!(
            click(&HitTarget::Body, &ctx(&Mode::Rest, None, None)),
            Effect::Dispatch(Action::Toggle)
        );
    }

    #[test]
    fn a_click_during_a_drop_does_nothing() {
        assert_eq!(
            click(&HitTarget::Body, &ctx(&Mode::Drop, None, None)),
            Effect::Nothing
        );
    }

    #[test]
    fn allow_and_deny_answer_the_first_pending_request() {
        let c = ctx(&Mode::Peek, Some("r1"), None);
        assert_eq!(
            act(ActionId::Allow, &c),
            Effect::Core(CoreCall::Approve("r1".into()))
        );
        assert_eq!(
            act(ActionId::Deny, &c),
            Effect::Core(CoreCall::Deny("r1".into()))
        );
        assert_eq!(
            act(ActionId::Deny, &ctx(&Mode::Peek, None, None)),
            Effect::Nothing
        );
    }

    #[test]
    fn item_actions_act_on_the_item_in_view() {
        let c = ctx(&Mode::Peek, None, Some(7));
        assert_eq!(act(ActionId::Copy, &c), Effect::Core(CoreCall::Copy(7)));
        assert_eq!(act(ActionId::Open, &c), Effect::Core(CoreCall::Open(7)));
        assert_eq!(
            act(ActionId::ShowInFolder, &c),
            Effect::Core(CoreCall::Reveal(7))
        );
        assert_eq!(act(ActionId::Retry, &c), Effect::Core(CoreCall::Retry(7)));
        let none = ctx(&Mode::Peek, None, None);
        assert_eq!(act(ActionId::Copy, &none), Effect::Nothing);
    }

    #[test]
    fn the_network_and_folder_actions_reach_the_core() {
        let c = ctx(&Mode::Peek, None, None);
        assert_eq!(
            act(ActionId::FixNetwork, &c),
            Effect::Core(CoreCall::FixNetwork)
        );
        assert_eq!(
            act(ActionId::ChangeFolder, &c),
            Effect::Core(CoreCall::ChangeFolder)
        );
    }

    #[test]
    fn the_pick_tray_chooses_a_target_by_button_or_by_card() {
        let c = ctx(&Mode::Pick, None, None);
        assert_eq!(
            act(
                ActionId::Choose {
                    target: "all".into()
                },
                &c
            ),
            Effect::Core(CoreCall::Choose("all".into()))
        );
        assert_eq!(
            click(&HitTarget::Target("shelf".into()), &c),
            Effect::Core(CoreCall::Choose("shelf".into()))
        );
        assert_eq!(
            act(ActionId::CancelPick, &c),
            Effect::Core(CoreCall::CancelPick)
        );
        assert_eq!(
            click(
                &HitTarget::Target("shelf".into()),
                &ctx(&Mode::Drop, None, None)
            ),
            Effect::Nothing
        );
    }

    #[test]
    fn view_opens_the_look_surface_for_that_item() {
        assert_eq!(
            act(ActionId::View { item_id: 4 }, &ctx(&Mode::Peek, None, None)),
            Effect::Dispatch(Action::OpenWeb {
                surface: WebSurface::Look { item_id: 4 }
            })
        );
    }
    #[test]
    fn opening_a_web_surface_is_announced_once() {
        let state = IslandState::default();
        let first = step(
            &state,
            &Action::OpenWeb {
                surface: WebSurface::Panel,
            },
        );
        assert_eq!(first.open, Some(WebSurface::Panel));
        let again = step(&first.state, &Action::WebReady);
        assert_eq!(again.open, None);
        assert_eq!(again.state.mode, Mode::Web(WebSurface::Panel));
    }

    #[test]
    fn an_action_that_changes_nothing_announces_nothing() {
        let s = step(&IslandState::default(), &Action::Escape);
        assert_eq!(s.open, None);
        assert_eq!(s.state, IslandState::default());
    }

    #[test]
    fn a_drop_with_no_drop_surface_goes_to_the_shelf() {
        assert_eq!(drop_target(None, false), DropAim::Shelf);
        assert_eq!(drop_target(None, true), DropAim::Notice);
        assert_eq!(
            drop_target(Some(&HitTarget::Target("a".into())), true),
            DropAim::Target("a".into())
        );
    }

    fn strip_state() -> IslandState {
        reduce(&IslandState::default(), &Action::HoverOpen)
    }

    #[test]
    fn strip_tabs_filters_and_empty_actions_change_the_strip_state() {
        use sharebhai_island_model::{StripFilter, StripTab};
        let st = strip_state();
        assert_eq!(
            strip_click(&StripTarget::Tab(StripTab::Pinned), &st),
            Effect::Dispatch(Action::StripTab {
                tab: StripTab::Pinned
            })
        );
        assert_eq!(
            strip_click(&StripTarget::Filter(StripFilter::Media), &st),
            Effect::Dispatch(Action::StripFilter {
                filter: StripFilter::Media
            })
        );
        assert_eq!(
            strip_click(&StripTarget::Empty(EmptyAction::Clear), &st),
            Effect::Dispatch(Action::ClearSearch)
        );
        assert_eq!(
            strip_click(&StripTarget::Empty(EmptyAction::All), &st),
            Effect::Dispatch(Action::StripFilter {
                filter: StripFilter::All
            })
        );
    }

    #[test]
    fn open_all_pairing_and_view_open_the_web_surfaces() {
        let st = strip_state();
        let web = |surface| Effect::Dispatch(Action::OpenWeb { surface });
        assert_eq!(
            strip_click(&StripTarget::OpenAll, &st),
            web(WebSurface::Panel)
        );
        assert_eq!(
            strip_click(&StripTarget::AddPhone, &st),
            web(WebSurface::AddPhone)
        );
        assert_eq!(
            strip_click(&StripTarget::Empty(EmptyAction::Pair), &st),
            web(WebSurface::AddPhone)
        );
        assert_eq!(
            strip_click(
                &StripTarget::CardAction {
                    item_id: 7,
                    action: CardAction::View
                },
                &st
            ),
            web(WebSurface::Look { item_id: 7 })
        );
    }

    #[test]
    fn card_actions_call_the_same_core_functions_as_the_web() {
        let st = strip_state();
        let call = |action| strip_click(&StripTarget::CardAction { item_id: 3, action }, &st);
        assert_eq!(call(CardAction::Copy), Effect::Core(CoreCall::Copy(3)));
        assert_eq!(
            call(CardAction::Cancel),
            Effect::Core(CoreCall::CancelTransfer(3))
        );
        assert_eq!(call(CardAction::Remove), Effect::Core(CoreCall::Delete(3)));
        assert_eq!(call(CardAction::Retry), Effect::Core(CoreCall::Retry(3)));
        assert_eq!(call(CardAction::More), Effect::Nothing);
        assert_eq!(call(CardAction::SendTo), Effect::Nothing);
        assert_eq!(
            strip_click(&StripTarget::Card { item_id: 3 }, &st),
            Effect::Nothing
        );
    }

    #[test]
    fn network_fixes_map_to_core_calls() {
        let st = strip_state();
        assert_eq!(
            strip_click(&StripTarget::MakePrivate, &st),
            Effect::Core(CoreCall::FixNetwork)
        );
        assert_eq!(
            strip_click(&StripTarget::ShareAnyway, &st),
            Effect::Core(CoreCall::ShareAnyway)
        );
    }

    #[test]
    fn send_needs_a_draft_and_the_fields_open_the_text_box() {
        let mut st = strip_state();
        assert_eq!(strip_click(&StripTarget::Send, &st), Effect::Nothing);
        st.strip.draft = "  ".into();
        assert_eq!(strip_click(&StripTarget::Send, &st), Effect::Nothing);
        st.strip.draft = "hello".into();
        assert_eq!(
            strip_click(&StripTarget::Send, &st),
            Effect::Core(CoreCall::SendText("hello".into()))
        );
        assert_eq!(
            strip_click(&StripTarget::Search, &st),
            Effect::Dispatch(Action::EditOpen {
                field: StripField::Search
            })
        );
        assert_eq!(
            strip_click(&StripTarget::Composer, &st),
            Effect::Dispatch(Action::EditOpen {
                field: StripField::Composer
            })
        );
    }
}
