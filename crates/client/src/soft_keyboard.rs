//! Android soft-keyboard text for focused text fields.
//!
//! `GameActivity` reports on-screen keyboard typing as a whole-text state, which winit drops.
//! This module mirrors that state into the focused [`EditableText`](bevy::text::EditableText)
//! and pushes field changes back, so typing, filters, and hardware keys agree on one value.

use bevy::text::TextEdit;
#[cfg(target_os = "android")]
use bevy::{input_focus::InputFocus, prelude::*, text::EditableText, ui_widgets::TextInput};

#[cfg(target_os = "android")]
pub struct SoftKeyboardPlugin;

#[cfg(target_os = "android")]
impl Plugin for SoftKeyboardPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mirror>()
            .add_systems(Update, mirror_soft_keyboard);
    }
}

/// The focused field and the text it last shared with the keyboard.
#[cfg(target_os = "android")]
#[derive(Resource, Default)]
struct Mirror {
    field: Option<Entity>,
    text: String,
}

#[derive(Debug, PartialEq, Eq)]
enum Sync {
    Idle,
    /// The keyboard changed the text; replace the field's value.
    ToField(String),
    /// The field changed on its own (hardware keys, filters); tell the keyboard.
    ToKeyboard(String),
}

/// Decides which side changed since both last held `shared`. Keyboard edits win, because the field
/// pushes its value back on the next frame if it filters or rejects them.
fn reconcile(shared: &str, field: &str, keyboard: &str) -> Sync {
    if keyboard != shared {
        Sync::ToField(keyboard.to_owned())
    } else if field != shared {
        Sync::ToKeyboard(field.to_owned())
    } else {
        Sync::Idle
    }
}

/// Edits that replace a field's whole value, keeping its filter and length limit.
fn replace_edits(text: &str) -> [TextEdit; 2] {
    let write = if text.is_empty() {
        TextEdit::Delete
    } else {
        TextEdit::Insert(text.into())
    };
    [TextEdit::SelectAll, write]
}

#[cfg(target_os = "android")]
fn mirror_soft_keyboard(
    focus: Res<InputFocus>,
    mut mirror: ResMut<Mirror>,
    mut fields: Query<&mut EditableText, With<TextInput>>,
) {
    let Some(app) = bevy::android::ANDROID_APP.get() else {
        return;
    };
    let focused = focus.get().filter(|entity| fields.contains(*entity));
    let Some(entity) = focused else {
        mirror.field = None;
        return;
    };
    let Ok(mut field) = fields.get_mut(entity) else {
        return;
    };
    let value = field.value().to_string();
    if mirror.field != Some(entity) {
        mirror.field = Some(entity);
        send_to_keyboard(app, &value);
        mirror.text = value;
        return;
    }
    match reconcile(&mirror.text, &value, &app.text_input_state().text) {
        Sync::Idle => {}
        Sync::ToField(text) => {
            for edit in replace_edits(&text) {
                field.queue_edit(edit);
            }
            mirror.text = text;
        }
        Sync::ToKeyboard(text) => {
            send_to_keyboard(app, &text);
            mirror.text = text;
        }
    }
}

#[cfg(target_os = "android")]
fn send_to_keyboard(app: &bevy::android::android_activity::AndroidApp, text: &str) {
    use bevy::android::android_activity::input::{TextInputState, TextSpan};
    // Android measures text positions in UTF-16 units.
    let end = text.encode_utf16().count();
    app.set_text_input_state(TextInputState {
        text: text.to_owned(),
        selection: TextSpan { start: end, end },
        compose_region: None,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_edits_replace_the_field() {
        assert_eq!(reconcile("Ann", "Ann", "Anna"), Sync::ToField("Anna".into()));
        // Keyboard typing wins even when a hardware key changed the field in the same frame.
        assert_eq!(reconcile("Ann", "An", "Anna"), Sync::ToField("Anna".into()));
    }

    #[test]
    fn field_changes_reach_the_keyboard() {
        // A filter rejected the keyboard's text, or a hardware key edited the field.
        assert_eq!(reconcile("ab!", "ab", "ab!"), Sync::ToKeyboard("ab".into()));
        assert_eq!(reconcile("ab", "ab", "ab"), Sync::Idle);
    }

    #[test]
    fn clearing_the_field_deletes_the_selection() {
        assert!(matches!(replace_edits(""), [TextEdit::SelectAll, TextEdit::Delete]));
        assert!(matches!(
            replace_edits("Ann"),
            [TextEdit::SelectAll, TextEdit::Insert(text)] if text == "Ann"
        ));
    }
}
