//! The items of an icon view: the files of Caja, of GTK 3's own icon view,
//! and of the one of GTK 4 (the files of GNOME's Files).
//!
//! They have the role of a picture, say neither that they are enabled nor
//! that they are not, and GTK's own give their caption as text, not as a
//! name. To the user they are the items of a list, as Windows Explorer's.
//!
//! GTK 4 says of such a view that it is a table, and of its items that they
//! are cells right in it, in no row, each with its place among all of them.
//! The cells are repaired where the snapshot is (`auri_ax::quirks`), and
//! the view here.

use super::*;
use crate::provider::document::raw;

/// Characters of a caption read at most.
const MAX_CAPTION: i32 = 1000;

impl AtspiProvider {
    /// Make of `s`, an object of the role of an icon, an item of the icon
    /// view it is in. One in anything else (the picture in a text field) is
    /// left as it is.
    pub(in crate::provider) async fn icon_item(&self, node: &NodeId, s: &mut Snapshot) {
        let Some(parent) = s.parent.clone().filter(|_| s.states.contains(State::Focusable)) else { return };
        if self.raw_role(&parent).await != Ok(raw::LAYERED_PANE) {
            return;
        }
        s.role = Some(Role::ListItem);
        s.states = s.states.with(State::Enabled).with(State::Sensitive);
        self.icon_selected(node, &parent, s).await;
        if s.name.trim().is_empty() {
            if let Some(caption) = self.icon_caption(node).await {
                (s.name, s.name_source) = (caption, NameSource::Content);
            }
        }
    }

    /// The caption of an icon of GTK's own view, which it gives as text.
    pub(in crate::provider) async fn icon_caption(&self, node: &NodeId) -> Option<String> {
        let caption: AxResult<String> = self.caller.call(&node.app, &node.path, IFACE_TEXT, "GetText", &(0i32, MAX_CAPTION)).await;
        caption.ok().map(|c| c.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|c| !c.is_empty())
    }

    /// Make of `s`, a table of GTK 4, the list it is to the user when its
    /// items have a place among all of them, which no cell of a row has.
    pub(in crate::provider) async fn icon_view(&self, node: &NodeId, s: &mut Snapshot) {
        let first: AxResult<ObjRef> = self.caller.call(&node.app, &node.path, IFACE_ACCESSIBLE, "GetChildAtIndex", &(0i32,)).await;
        let Some(first) = first.ok().and_then(|first| self.node_of(&first)) else { return };
        let (role, attributes) = tokio::join!(
            self.raw_role(&first),
            self.caller.call::<_, HashMap<String, String>>(&first.app, &first.path, IFACE_ACCESSIBLE, "GetAttributes", &()),
        );
        if role == Ok(raw::TABLE_CELL) && attributes.is_ok_and(|a| a.contains_key("posinset")) {
            s.role = Some(Role::List);
        }
    }

    /// Whether the icon is selected, asked of its view: Caja's icons never
    /// say it of themselves, and report nothing but that it changed.
    async fn icon_selected(&self, node: &NodeId, view: &NodeId, s: &mut Snapshot) {
        if s.states.contains(State::Selected) {
            return;
        }
        let place: AxResult<i32> = self.caller.call(&node.app, &node.path, IFACE_ACCESSIBLE, "GetIndexInParent", &()).await;
        let Ok(place) = place else { return };
        let selected: AxResult<bool> = self.caller.call(&view.app, &view.path, IFACE_SELECTION, "IsChildSelected", &(place,)).await;
        if let Ok(selected) = selected {
            s.states = s.states.with(State::Selectable);
            // Caja selects several in every view of icons, and its view does not say so.
            s.in_multiselect = true;
            if selected {
                s.states = s.states.with(State::Selected);
            }
        }
    }
}
