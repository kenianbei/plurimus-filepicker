use bevy_ecs::change_detection::{DetectChanges, Ref};
use bevy_ecs::prelude::{Query, Res};
use plurimus_core::UiWidget;
use plurimus_ui::bevy_input_focus::InputFocus;
use plurimus_ui::{StateQuery, Stylable, StylistCache, UiTheme, observed};
use plurimus_widgets::ratatui_widgets::paragraph::Paragraph;

use crate::parts::{FilePickerParts, FilePickerPrompt};
use crate::picker::{FilePicker, FilePickerLook};

type Pickers<'w, 's> = Query<
    'w,
    's,
    (
        StateQuery<'static>,
        Ref<'static, FilePickerLook>,
        &'static FilePickerParts,
        &'static mut StylistCache,
    ),
    Stylable<FilePicker>,
>;

/// Draws the prompt into its part, styled by the picker's state and
/// focused while the field is. A prompt a host took the widget from, or
/// exempted with `StylistDisabled`, is skipped.
pub(crate) fn style_file_pickers(
    theme: Res<UiTheme>,
    focus: Res<InputFocus>,
    mut pickers: Pickers,
    mut prompts: Query<&mut UiWidget, Stylable<FilePickerPrompt>>,
) {
    for (state, look, parts, mut cache) in &mut pickers {
        // Before `redraws`, which records the draw as done.
        let Ok(mut widget) = prompts.get_mut(parts.prompt) else {
            continue;
        };
        let is_focused = focus.get() == Some(parts.field);
        let next = observed(state, &focus, 0).with_focused(is_focused);
        if !cache.redraws(next, theme.is_changed() || look.is_changed()) {
            continue;
        }
        let paragraph = Paragraph::new(look.prompt.clone()).style(next.style(&theme));
        *widget = UiWidget::new(paragraph);
    }
}
