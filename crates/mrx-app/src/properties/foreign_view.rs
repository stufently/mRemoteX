//! The properties of a connection of another program. The user can keep them right here, but
//! nothing of SSH belongs to it, and what it is and where it goes only the other program knows.

use gpui_kit::component::v_flex;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Div};
use mrx_core::{Node, Resolved, SecretKind};

use super::Properties;
use super::fields::Field;
use crate::strings;
use crate::visible::visible_text;

impl Properties {
    pub(super) fn foreign_fields(
        &self,
        node: &Node,
        protocol: &str,
        host: &str,
        settings: &Resolved,
        cx: &Context<Self>,
    ) -> Div {
        let text = |field| self.text_field(field, node, settings, cx);
        let fixed = |id, label, value: &str| {
            let value = match value {
                "" => strings::NOTHING_SET.to_owned(),
                value => visible_text(value),
            };
            self.row(label, None, cx).child(self.value(id, value, cx))
        };
        v_flex()
            .p_3()
            .gap_3()
            .child(text(Field::Name))
            .child(fixed("prop-type", strings::PROPERTY_TYPE, protocol))
            .child(fixed("prop-host", strings::PROPERTY_HOST, host))
            .child(text(Field::Description))
            .child(text(Field::Port))
            .child(text(Field::User))
            .child(self.secret(SecretKind::Password, settings, cx))
    }
}
