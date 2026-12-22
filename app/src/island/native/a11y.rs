use std::sync::{Arc, Mutex};

use accesskit::{Action, ActionRequest, Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate};
use sharebhai_glass::{A11yNode, ActionId};

pub const ROOT: NodeId = NodeId(u64::MAX);

pub fn tree_update(nodes: &[A11yNode], scale: f64, offset: (i32, i32), name: &str) -> TreeUpdate {
    let mut out = Vec::with_capacity(nodes.len() + 1);
    let children: Vec<NodeId> = nodes
        .iter()
        .filter(|n| !nodes.iter().any(|p| p.children.contains(&n.id)))
        .map(|n| n.id)
        .collect();
    let mut root = Node::new(Role::Window);
    root.set_label(name);
    root.set_children(children);
    out.push((ROOT, root));
    for n in nodes {
        let mut node = Node::new(n.role);
        node.set_label(n.name.clone());
        let r = n.rect.device(scale);
        node.set_bounds(Rect {
            x0: r.x0 + f64::from(offset.0),
            y0: r.y0 + f64::from(offset.1),
            x1: r.x1 + f64::from(offset.0),
            y1: r.y1 + f64::from(offset.1),
        });
        if let Some(v) = n.value {
            node.set_numeric_value(v);
        }
        if let Some(live) = n.live {
            node.set_live(live);
        }
        if n.focusable {
            node.add_action(Action::Focus);
        }
        if n.selectable {
            node.set_selected(n.selected);
        }
        if n.action.is_some() {
            node.add_action(Action::Click);
        }
        node.set_children(n.children.clone());
        out.push((n.id, node));
    }
    TreeUpdate {
        nodes: out,
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus: ROOT,
    }
}

pub fn action_for(nodes: &[A11yNode], request: &ActionRequest) -> Option<ActionId> {
    if request.action != Action::Click {
        return None;
    }
    nodes
        .iter()
        .find(|n| n.id == request.target_node)
        .and_then(|n| n.action.clone())
}

#[derive(Clone, Default)]
pub struct Shared {
    nodes: Arc<Mutex<Vec<A11yNode>>>,
    clicks: Arc<Mutex<Vec<ActionId>>>,
}

impl Shared {
    pub fn set_nodes(&self, nodes: &[A11yNode]) {
        *self.nodes.lock().unwrap_or_else(|e| e.into_inner()) = nodes.to_vec();
    }

    pub fn nodes(&self) -> Vec<A11yNode> {
        self.nodes.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn take_clicks(&self) -> Vec<ActionId> {
        std::mem::take(&mut *self.clicks.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn click(&self, id: ActionId) {
        self.clicks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sharebhai_glass::{Live, LogicalRect};

    fn button(id: u64) -> A11yNode {
        A11yNode {
            id: NodeId(id),
            role: Role::Button,
            name: "Allow".into(),
            rect: LogicalRect::new(10.0, 10.0, 60.0, 30.0),
            value: None,
            live: None,
            focusable: true,
            selectable: false,
            selected: false,
            action: Some(ActionId::Allow),
            children: Vec::new(),
        }
    }

    fn label(id: u64) -> A11yNode {
        A11yNode {
            id: NodeId(id),
            role: Role::Label,
            name: "Galaxy wants to connect".into(),
            rect: LogicalRect::new(0.0, 0.0, 100.0, 20.0),
            value: None,
            live: Some(Live::Polite),
            focusable: false,
            selectable: false,
            selected: false,
            action: None,
            children: Vec::new(),
        }
    }

    #[test]
    fn the_window_is_the_root_and_holds_the_top_level_nodes() {
        let u = tree_update(&[label(1), button(2)], 1.0, (0, 0), "sharebhai");
        let root = &u.nodes[0].1;
        assert_eq!(u.nodes[0].0, ROOT);
        assert_eq!(root.children(), &[NodeId(1), NodeId(2)]);
        assert_eq!(u.nodes.len(), 3);
        assert_eq!(u.focus, ROOT);
    }

    #[test]
    fn a_child_is_not_also_a_root_child() {
        let mut parent = label(1);
        parent.children = vec![NodeId(2)];
        let u = tree_update(&[parent, button(2)], 1.0, (0, 0), "sharebhai");
        assert_eq!(u.nodes[0].1.children(), &[NodeId(1)]);
    }

    #[test]
    fn bounds_are_in_window_pixels() {
        let u = tree_update(&[button(2)], 2.0, (100, 5), "sharebhai");
        let b = u.nodes[1].1.bounds().expect("bounds");
        assert_eq!((b.x0, b.y0, b.x1, b.y1), (120.0, 25.0, 220.0, 65.0));
    }

    #[test]
    fn a_click_on_a_button_names_its_action() {
        let nodes = [button(2)];
        let req = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(2),
            data: None,
        };
        assert_eq!(action_for(&nodes, &req), Some(ActionId::Allow));
        let focus = ActionRequest {
            action: Action::Focus,
            ..req
        };
        assert_eq!(action_for(&nodes, &focus), None);
    }

    #[test]
    fn a_click_on_a_label_names_nothing() {
        let req = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(1),
            data: None,
        };
        assert_eq!(action_for(&[label(1)], &req), None);
    }
}
