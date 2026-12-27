//! The items of an icon view: the files of Caja, and of GTK 3's own icon view.
//!
//! They have the role of a picture, say neither that they are enabled nor
//! that they are not, and GTK's own give their caption as text, not as a
//! name. To the user they are the items of a list, as Windows Explorer's.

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
            let caption: AxResult<String> = self.caller.call(&node.app, &node.path, IFACE_TEXT, "GetText", &(0i32, MAX_CAPTION)).await;
            if let Some(caption) = caption.ok().map(|c| c.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|c| !c.is_empty()) {
                (s.name, s.name_source) = (caption, NameSource::Content);
            }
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
