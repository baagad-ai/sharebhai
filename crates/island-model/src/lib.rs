use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BhaiState {
    Rest,
    Blink,
    Glance,
    Listening,
    Busy,
    Surprised,
    Happy,
    Wink,
    Worried,
    Sleepy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconName {
    Copy,
    Link,
    File,
    Text,
    Pin,
    Trash,
    Open,
    Send,
    Up,
    Folder,
    Search,
    More,
    Phone,
    Phones,
    Lock,
    Unlock,
    Check,
    X,
    Plus,
    Image,
    Gear,
    Shield,
    Wifi,
    Clock,
    Board,
    Download,
    Paste,
    Chev,
    Down,
    Back,
    Eye,
    Shelf,
    Pc,
    Play,
    Alert,
    Refresh,
    Edit,
    Qr,
    Camera,
    Video,
    Sliders,
    All,
    Cert,
    Keyboard,
    Hand,
}

pub const PUBLIC_TITLE: &str = "Phones can't reach this PC";
pub const PUBLIC_BODY: &str = "This Wi-Fi is set to Public.";
pub const PUBLIC_ASKS: &str = "Windows asks for your permission once.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    Normal,
    Dim,
    Bad,
    Warn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Right {
    Pct,
    None,
    Retry,
    Fix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Lead {
    Bhai { state: BhaiState },
    Icon { name: IconName },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum WebSurface {
    Panel,
    AddPhone,
    Setup,
    Tour,
    Look { item_id: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LeaveTo {
    Strip,
    Rest,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapsuleView {
    pub lead: Lead,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub em: Option<String>,
    pub tone: Tone,
    pub right: Right,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pct: Option<u8>,
    #[serde(default)]
    pub phones: u32,
    pub transfer: bool,
    pub error: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ButtonVariant {
    Primary,
    Glass,
    Quiet,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ActionId {
    Deny,
    Allow,
    Copy,
    Open,
    ShowInFolder,
    View { item_id: u64 },
    CancelTransfer { transfer_id: u64 },
    Retry,
    AddPhone,
    FixNetwork,
    Choose { target: String },
    CancelPick,
    GetStarted,
    ChangeFolder,
    SkipSetup,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ButtonView {
    pub action: ActionId,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<IconName>,
    pub variant: ButtonVariant,
    #[serde(default)]
    pub disabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PeekKind {
    Item,
    Pair,
    Notice,
    Sending,
    Missed,
    Folder,
    Copied,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PeekRole {
    Status,
    AlertDialog,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PeekBody {
    None,
    Text { text: String },
    Link { host: String, rest: String },
    Thumb { item_id: u64 },
    Progress { value: f32, label: String },
    Code { code: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeekView {
    pub kind: PeekKind,
    pub role: PeekRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub lead: Lead,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    pub body: PeekBody,
    #[serde(default)]
    pub errors: Vec<String>,
    #[serde(default)]
    pub actions: Vec<ButtonView>,
    pub held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TargetTone {
    Default,
    Away,
    Add,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetView {
    pub id: String,
    pub title: String,
    pub sub: String,
    pub icon: IconName,
    pub tone: TargetTone,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraggedChip {
    pub name: String,
    pub more: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DropView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<BhaiState>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chip: Option<DraggedChip>,
    pub hint: String,
    pub targets: Vec<TargetView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hot: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<BhaiState>,
    pub heading: String,
    pub shown_heading: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skipped: Option<String>,
    pub cancel: ButtonView,
    pub targets: Vec<TargetView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hot: Option<String>,
    pub busy: bool,
    #[serde(default)]
    pub errors: Vec<String>,
    pub hint: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpeningState {
    Opening,
    Failed,
    RuntimeMissing,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningView {
    pub surface: WebSurface,
    pub state: OpeningState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<BhaiState>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry: Option<ButtonView>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupWelcomeView {
    pub step: u8,
    pub steps: u8,
    pub title: String,
    pub leads: Vec<String>,
    pub folder: String,
    pub demo_line: String,
    pub demo_em: String,
    pub change_folder: ButtonView,
    pub start: ButtonView,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StripTab {
    Recent,
    Pinned,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripTabView {
    pub tab: StripTab,
    pub label: String,
    pub count: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CardAction {
    Copy,
    View,
    Cancel,
    SendTo,
    Remove,
    Retry,
    More,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardView {
    pub item_id: u64,
    pub icon: IconName,
    pub kind: String,
    pub title: String,
    pub meta: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
    pub failed: bool,
    pub pinned: bool,
    pub actions: Vec<CardAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(default)]
    pub name_in_row: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<CardLink>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_line: Option<String>,
    #[serde(default)]
    pub aria: String,
    #[serde(default)]
    pub pick_label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardLink {
    pub host: String,
    pub rest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmptyView {
    pub title: String,
    pub sub: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<BhaiState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<EmptyAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_label: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EmptyAction {
    Pair,
    Clear,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StripFilter {
    All,
    Media,
    Files,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterChipView {
    pub filter: StripFilter,
    pub label: String,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PresenceKind {
    Here,
    Away,
    Blocked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLineView {
    pub id: String,
    pub name: String,
    pub presence: PresenceKind,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<BhaiState>,
    pub tabs: Vec<StripTabView>,
    pub tab: StripTab,
    pub query: String,
    pub pairings: Vec<PeekView>,
    pub cards: Vec<CardView>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub empty: Option<EmptyView>,
    pub draft: String,
    #[serde(default)]
    pub filters: Vec<FilterChipView>,
    #[serde(default)]
    pub devices: Vec<DeviceLineView>,
    #[serde(default)]
    pub composer: bool,
    #[serde(default)]
    pub public_fix: bool,
    #[serde(default)]
    pub search_focused: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "surface", content = "view", rename_all = "camelCase")]
pub enum Surface {
    Rest(CapsuleView),
    Peek(PeekView),
    Drop(DropView),
    Pick(PickView),
    Opening(OpeningView),
    SetupWelcome(SetupWelcomeView),
    Strip(StripView),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capsule() -> CapsuleView {
        CapsuleView {
            lead: Lead::Bhai {
                state: BhaiState::Rest,
            },
            text: "Link from Pixel 8".into(),
            em: Some("· now".into()),
            tone: Tone::Normal,
            right: Right::None,
            pct: None,
            phones: 2,
            transfer: false,
            error: false,
        }
    }

    #[test]
    fn a_capsule_view_serialises_like_the_typescript_one() {
        let json = serde_json::to_value(capsule()).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "lead": {"kind": "bhai", "state": "rest"},
                "text": "Link from Pixel 8",
                "em": "· now",
                "tone": "normal",
                "right": "none",
                "phones": 2,
                "transfer": false,
                "error": false
            })
        );
    }

    #[test]
    fn an_icon_lead_uses_the_lowercase_icon_name() {
        let json = serde_json::to_value(Lead::Icon { name: IconName::X }).unwrap();
        assert_eq!(json, serde_json::json!({"kind": "icon", "name": "x"}));
    }

    #[test]
    fn a_surface_round_trips_through_its_fixture_json() {
        let surface = Surface::Rest(capsule());
        let text = serde_json::to_string(&surface).unwrap();
        assert!(text.starts_with(r#"{"surface":"rest","view":{"#));
        assert_eq!(serde_json::from_str::<Surface>(&text).unwrap(), surface);
    }

    #[test]
    fn a_look_surface_names_its_item() {
        let json = serde_json::to_value(WebSurface::Look { item_id: 7 }).unwrap();
        assert_eq!(json, serde_json::json!({"kind": "look", "itemId": 7}));
    }

    #[test]
    fn an_action_that_chooses_a_target_names_it() {
        let json = serde_json::to_value(ActionId::Choose {
            target: "shelf".into(),
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "choose", "target": "shelf"})
        );
    }
}
