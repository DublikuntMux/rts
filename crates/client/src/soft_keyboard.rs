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

/// The focused field and its link to the keyboard.
#[cfg(target_os = "android")]
#[derive(Resource, Default)]
struct Mirror {
    field: Option<Entity>,
    link: Link,
}

#[derive(Debug, PartialEq, Eq)]
enum Sync {
    Idle,
    /// The keyboard changed the text; replace the field's value.
    ToField(String),
    /// The field changed on its own (hardware keys, filters); tell the keyboard.
    ToKeyboard(String),
}

/// What the field last read from the keyboard and last sent to it.
///
/// Sending reaches the keyboard on a later frame, so until then reads return the old text.
/// Only a change in what the keyboard reports counts as typing, and each field value is sent once.
#[derive(Default)]
struct Link {
    keyboard: String,
    sent: Option<String>,
}

impl Link {
    /// Starts a link after sending `field` to a keyboard that currently reports `keyboard`.
    fn focused(keyboard: &str, field: &str) -> Self {
        Self {
            keyboard: keyboard.to_owned(),
            sent: Some(field.to_owned()),
        }
    }

    fn update(&mut self, field: &str, keyboard: &str) -> Sync {
        if keyboard != self.keyboard {
            keyboard.clone_into(&mut self.keyboard);
            // The keyboard moved on from what was sent, so a rejected edit is sent back again.
            self.sent = None;
            if keyboard != field {
                return Sync::ToField(keyboard.to_owned());
            }
        } else if field != keyboard && self.sent.as_deref() != Some(field) {
            self.sent = Some(field.to_owned());
            return Sync::ToKeyboard(field.to_owned());
        }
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
    let keyboard = app.text_input_state().text;
    if mirror.field != Some(entity) {
        mirror.field = Some(entity);
        send_to_keyboard(app, &value);
        mirror.link = Link::focused(&keyboard, &value);
        return;
    }
    match mirror.link.update(&value, &keyboard) {
        Sync::Idle => {}
        Sync::ToField(text) => {
            for edit in replace_edits(&text) {
                field.queue_edit(edit);
            }
        }
        Sync::ToKeyboard(text) => send_to_keyboard(app, &text),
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
        let mut link = Link::focused("Ann", "Ann");
        assert_eq!(link.update("Ann", "Anna"), Sync::ToField("Anna".into()));
        assert_eq!(link.update("Anna", "Anna"), Sync::Idle);
        // Keyboard typing wins even when a hardware key changed the field in the same frame.
        assert_eq!(link.update("Ann", "Annab"), Sync::ToField("Annab".into()));
    }

    #[test]
    fn stale_keyboard_text_after_focus_keeps_the_field() {
        // The keyboard still reports the previous field until the sent text arrives.
        let mut link = Link::focused("old", "Player");
        assert_eq!(link.update("Player", "old"), Sync::Idle);
        assert_eq!(link.update("Player", "Player"), Sync::Idle);
        assert_eq!(
            link.update("Player", "PlayerA"),
            Sync::ToField("PlayerA".into())
        );
    }

    #[test]
    fn field_changes_reach_the_keyboard_once() {
        let mut link = Link::focused("ab", "ab");
        // A hardware key edited the field.
        assert_eq!(link.update("abc", "ab"), Sync::ToKeyboard("abc".into()));
        assert_eq!(link.update("abc", "ab"), Sync::Idle);
        // A filter rejected typed text, which is sent back even though "abc" was sent before.
        assert_eq!(link.update("abc", "abc!"), Sync::ToField("abc!".into()));
        assert_eq!(link.update("abc", "abc!"), Sync::ToKeyboard("abc".into()));
        assert_eq!(link.update("abc", "abc"), Sync::Idle);
    }

    #[test]
    fn clearing_the_field_deletes_the_selection() {
        assert!(matches!(
            replace_edits(""),
            [TextEdit::SelectAll, TextEdit::Delete]
        ));
        assert!(matches!(
            replace_edits("Ann"),
            [TextEdit::SelectAll, TextEdit::Insert(text)] if text == "Ann"
        ));
    }
}
