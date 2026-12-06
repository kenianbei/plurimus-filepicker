//! The listing: what a picker lists, and how the rows and field draw.

mod support;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy_app::{App, Update};
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::prelude::{Commands, Entity, IntoScheduleConfigs, Query, With};
use plurimus_core::ratatui_core::layout::Rect;
use plurimus_core::ratatui_core::style::{Color, Style};
use plurimus_core::ratatui_core::text::Line;
use plurimus_core::{Hidden, Propagate, UiWidget};
use plurimus_filepicker::{
    FilePicker, FilePickerDecorator, FilePickerFloor, FilePickerLook, FilePickerPrompt,
    RowDecoration, file_picker,
};
use plurimus_ui::{
    ComputedDisabled, ComputedWidgetArea, InteractionDisabled, StylistDisabled, UiArea,
};
use plurimus_widgets::{ListBoxCursor, ListBoxSelectionMarker, ListBoxStripe, WidgetSystems};
use support::{
    app, composed_styled_frame, cursor, directory, field_of, focus, focused, list_of, path,
    placeholder_of, prompt_of, row_texts, rows, scratch, set_path, spawn_picker, spawn_picker_with,
    type_text,
};

#[test]
fn lists_directories_first_then_names_case_insensitively_without_hidden() {
    let dir = scratch();
    let mut app = app();
    spawn_picker(&mut app, dir.path());

    assert_eq!(rows(&app)[0], ">");
    assert_eq!(row_texts(&app), ["../", "sub/", "Zeta/", "a.txt", "b.txt"]);
}

#[test]
fn a_picker_over_the_working_directory_lists_it() {
    let mut app = app();
    spawn_picker(&mut app, std::path::Path::new("."));

    let texts = row_texts(&app);
    assert!(texts.iter().any(|row| row.starts_with("src/")), "{texts:?}");
}

#[test]
fn look_hidden_lists_dot_entries_dimmed() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerLook::default().with_hidden(true));
    app.update();

    assert_eq!(
        row_texts(&app),
        ["../", "sub/", "Zeta/", ".hidden", "a.txt", "b.txt"]
    );
    let styled = composed_styled_frame(&app);
    assert!(styled.contains("mods:DIM"), "hidden row is dim: {styled}");
}

#[test]
fn extensions_list_matching_files_and_every_directory() {
    let dir = scratch();
    std::fs::write(dir.path().join("c.toml"), "").unwrap();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    assert_eq!(
        row_texts(&app),
        ["../", "sub/", "Zeta/", "a.txt", "b.txt", "c.toml"]
    );

    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerLook::default().with_extensions(["TXT"]));
    app.update();
    assert_eq!(row_texts(&app), ["../", "sub/", "Zeta/", "a.txt", "b.txt"]);

    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerLook::default().with_extensions(["toml"]));
    app.update();
    assert_eq!(row_texts(&app), ["../", "sub/", "Zeta/", "c.toml"]);
}

#[test]
fn set_path_relists_and_filters() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());

    set_path(&mut app, entity, "sub/");
    assert_eq!(row_texts(&app), ["../", "inner.rs"]);

    set_path(&mut app, entity, "b.");
    assert_eq!(row_texts(&app), ["b.txt"]);
    assert_eq!(directory(&app, entity), dir.path());
}

#[test]
fn matched_characters_are_lit() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    set_path(&mut app, entity, "at");

    assert_eq!(row_texts(&app), ["a.txt"]);
    let styled = composed_styled_frame(&app);
    assert!(styled.contains("mods:BOLD"), "hits are bold: {styled}");
}

#[test]
fn nothing_matching_draws_the_placeholder_without_cursor() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    set_path(&mut app, entity, "zzz");

    assert_eq!(rows(&app)[1], "no match", "no gutter without a cursor");
    let list = list_of(&app, entity);
    assert_eq!(cursor(&app, list), None);
}

#[test]
fn the_placeholder_shows_only_while_nothing_matches() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let placeholder = placeholder_of(&app, entity);
    assert!(
        app.world().get::<Hidden>(placeholder).is_some(),
        "rows at first"
    );

    set_path(&mut app, entity, "zzz");
    assert!(app.world().get::<Hidden>(placeholder).is_none());

    set_path(&mut app, entity, "a.");
    assert!(app.world().get::<Hidden>(placeholder).is_some());
    assert_eq!(rows(&app)[1], "> a.txt");
}

#[test]
fn a_hidden_picker_keeps_its_placeholder_hidden() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let placeholder = placeholder_of(&app, entity);
    let is_hidden = |app: &App| app.world().get::<Hidden>(placeholder).is_some();
    set_path(&mut app, entity, "zzz");
    app.world_mut().entity_mut(entity).insert(Propagate(Hidden));
    app.update();
    assert!(is_hidden(&app));

    set_path(&mut app, entity, "a.");
    set_path(&mut app, entity, "zzz");
    assert!(is_hidden(&app), "shown under a hidden picker");

    set_path(&mut app, entity, "a.");
    app.world_mut()
        .entity_mut(entity)
        .remove::<Propagate<Hidden>>();
    app.update();
    assert!(is_hidden(&app), "rows are listed");

    app.world_mut().entity_mut(entity).insert(Propagate(Hidden));
    set_path(&mut app, entity, "zzz");
    app.world_mut()
        .entity_mut(entity)
        .remove::<Propagate<Hidden>>();
    app.update();
    assert!(!is_hidden(&app), "nothing matches");
}

#[test]
fn the_placeholder_draws_the_looks_words_and_follows_a_reworded_look() {
    let dir = scratch();
    let mut app = app();
    let look = FilePickerLook::default().with_no_match("keine");
    let entity = spawn_picker_with(&mut app, dir.path(), look);
    set_path(&mut app, entity, "zzz");
    assert_eq!(rows(&app)[1], "keine");

    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerLook::default().with_no_match("nada"));
    app.update();
    assert_eq!(rows(&app)[1], "nada");
}

#[test]
fn a_picker_spawned_ahead_of_the_stylists_is_worded_once_its_parts_land() {
    let dir = scratch();
    let base = dir.path().to_path_buf();
    let mut app = app();
    let spawn_once = move |pickers: Query<(), With<FilePicker>>, mut commands: Commands| {
        if pickers.is_empty() {
            commands.spawn((
                file_picker(&base),
                UiArea::Fixed(Rect::new(0, 0, support::COLS, support::ROWS)),
            ));
        }
    };
    app.add_systems(Update, spawn_once.before(WidgetSystems::Style));
    app.update();
    app.update();
    let entity = app
        .world_mut()
        .query_filtered::<Entity, With<FilePicker>>()
        .single(app.world())
        .unwrap();
    set_path(&mut app, entity, "zzz");

    assert_eq!(rows(&app)[1], "no match");
}

#[test]
fn a_placeholder_exempt_from_the_stylist_keeps_its_widget() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let placeholder = placeholder_of(&app, entity);
    app.world_mut()
        .entity_mut(placeholder)
        .insert((StylistDisabled, UiWidget::default()));
    set_path(&mut app, entity, "zzz");
    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerLook::default().with_no_match("nada"));
    app.update();

    assert_eq!(rows(&app)[1], "");
}

#[test]
fn cursor_opens_after_the_parent_row_and_on_the_first_match() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let list = list_of(&app, entity);
    let row = |app: &bevy_app::App, index: usize| app.world().get::<Children>(list).unwrap()[index];

    assert_eq!(cursor(&app, list), Some(row(&app, 1)));
    set_path(&mut app, entity, "t");
    assert_eq!(row_texts(&app), ["a.txt", "b.txt", "Zeta/"]);
    assert_eq!(cursor(&app, list), Some(row(&app, 0)));

    set_path(&mut app, entity, "Zeta/");
    assert_eq!(row_texts(&app), ["../"]);
    assert_eq!(cursor(&app, list), Some(row(&app, 0)));
}

#[test]
fn no_parent_row_at_the_root() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());

    set_path(&mut app, entity, "/");
    assert_ne!(row_texts(&app)[0], "../");
}

#[test]
fn unreadable_directory_lists_only_the_parent_and_keeps_the_field() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    set_path(&mut app, entity, "nope/");

    assert_eq!(row_texts(&app), ["../"]);
    assert_eq!(path(&app, entity), "nope/");
}

#[test]
fn floor_clamps_the_field_back() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerFloor(Some(dir.path().to_owned())));
    app.update();
    set_path(&mut app, entity, "../");

    assert_eq!(directory(&app, entity), dir.path());
    assert_eq!(FilePicker::filter(path(&app, entity)), "");
    assert_eq!(row_texts(&app), ["sub/", "Zeta/", "a.txt", "b.txt"]);
}

#[test]
fn a_relative_floor_resolves_against_the_base() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerFloor(Some("sub".into())));
    app.update();

    assert_eq!(path(&app, entity), "sub/");
    assert_eq!(directory(&app, entity), dir.path().join("sub"));
    assert_eq!(row_texts(&app), ["inner.rs"]);
}

#[test]
fn disabling_the_picker_disables_its_list() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let list = list_of(&app, entity);
    app.world_mut()
        .entity_mut(entity)
        .insert(InteractionDisabled);
    app.update();
    assert!(app.world().get::<ComputedDisabled>(list).is_some());
    type_text(&mut app, "ab");
    assert_eq!(path(&app, entity), "");

    app.world_mut()
        .entity_mut(entity)
        .remove::<InteractionDisabled>();
    app.update();
    assert!(app.world().get::<ComputedDisabled>(list).is_none());
    type_text(&mut app, "ab");
    assert_eq!(path(&app, entity), "ab");
}

#[test]
fn a_picker_under_a_disabled_ancestor_takes_no_keys() {
    let dir = scratch();
    let mut app = app();
    let parent = app.world_mut().spawn(InteractionDisabled).id();
    let entity = spawn_picker_with(&mut app, dir.path(), ChildOf(parent));
    let list = list_of(&app, entity);
    assert_eq!(focused(&app), Some(field_of(&app, entity)));
    assert!(app.world().get::<ComputedDisabled>(list).is_some());

    type_text(&mut app, "ab");

    assert_eq!(path(&app, entity), "");
}

#[test]
fn focusing_the_picker_lands_on_its_field() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let field = field_of(&app, entity);
    assert_eq!(focused(&app), Some(field));

    focus(&mut app, entity);
    app.update();
    assert_eq!(focused(&app), Some(field));
}

#[test]
fn field_shows_prompt_text_and_caret_while_focused() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    set_path(&mut app, entity, "b.");

    assert_eq!(rows(&app)[0], "> b.");
    let styled = composed_styled_frame(&app);
    let caret_row = styled.lines().nth(support::ROWS as usize + 1).unwrap();
    assert_ne!(
        &caret_row[4..5],
        &caret_row[3..4],
        "the caret cell is styled unlike the text before it: {styled}"
    );
}

#[test]
fn the_field_follows_the_prompts_width() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let (prompt, field) = (prompt_of(&app, entity), field_of(&app, entity));
    set_path(&mut app, entity, "b.");
    let area_of = |app: &App, part| app.world().get::<ComputedWidgetArea>(part).unwrap().0;
    assert!(app.world().get::<FilePickerPrompt>(prompt).is_some());
    assert_eq!(area_of(&app, prompt), Rect::new(0, 0, 2, 1));

    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerLook::default().with_prompt("abc> "));
    app.update();

    assert_eq!(area_of(&app, prompt), Rect::new(0, 0, 5, 1));
    assert_eq!(area_of(&app, field), Rect::new(5, 0, support::COLS - 5, 1));
    assert_eq!(rows(&app)[0], "abc> b.");
}

#[test]
fn a_part_without_a_ui_area_is_the_hosts() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let parts = [list_of(&app, entity), placeholder_of(&app, entity)];
    let hosts = ComputedWidgetArea(Rect::new(1, 1, 3, 3));
    for part in parts {
        app.world_mut()
            .entity_mut(part)
            .remove::<UiArea>()
            .insert(hosts);
    }

    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerLook::default().with_prompt("abc> "));
    app.update();

    for part in parts {
        assert!(app.world().get::<UiArea>(part).is_none());
        assert_eq!(app.world().get::<ComputedWidgetArea>(part), Some(&hosts));
    }
}

#[test]
fn a_prompt_without_its_widget_leaves_the_row_to_the_field() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let prompt = prompt_of(&app, entity);
    app.world_mut().entity_mut(prompt).remove::<UiWidget>();
    set_path(&mut app, entity, "b.");

    assert_eq!(rows(&app)[0], "  b.");
}

#[test]
fn a_prompt_exempt_from_styling_is_not_drawn() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let prompt = prompt_of(&app, entity);
    app.world_mut()
        .entity_mut(prompt)
        .insert((StylistDisabled, UiWidget::default()));
    set_path(&mut app, entity, "b.");
    app.world_mut()
        .entity_mut(entity)
        .insert(FilePickerLook::default());
    app.update();

    assert_eq!(rows(&app)[0], "  b.");
}

const BADGE: &str = "X";

#[test]
fn a_decorator_badges_files_and_leaves_directories_alone() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let badge = FilePickerDecorator(Box::new(|_: &Path| {
        RowDecoration::default().with_trailing(BADGE)
    }));
    app.world_mut().entity_mut(entity).insert(badge);
    app.update();

    let texts = row_texts(&app);
    let badged: Vec<&str> = texts
        .iter()
        .filter(|row| row.ends_with(BADGE))
        .map(|row| row.split_whitespace().next().unwrap_or_default())
        .collect();
    assert_eq!(badged, ["a.txt", "b.txt"], "{texts:?}");
}

#[test]
fn a_decoration_style_lays_over_the_hidden_dim() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let red = FilePickerDecorator(Box::new(|_: &Path| {
        RowDecoration::default().with_style(Style::new().fg(Color::Red))
    }));
    app.world_mut()
        .entity_mut(entity)
        .insert((red, FilePickerLook::default().with_hidden(true)));
    app.update();

    let styled = composed_styled_frame(&app);
    assert!(
        styled
            .lines()
            .any(|line| line.contains("fg:Some(Red)") && line.contains("DIM")),
        "{styled}"
    );
}

#[test]
fn a_decorator_runs_once_per_directory_read() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let decorator = FilePickerDecorator(Box::new(move |_: &Path| {
        counted.fetch_add(1, Ordering::Relaxed);
        RowDecoration::default()
    }));
    app.world_mut().entity_mut(entity).insert(decorator);
    app.update();
    assert_eq!(calls.load(Ordering::Relaxed), 3, "three files, hidden too");

    set_path(&mut app, entity, "a");
    set_path(&mut app, entity, "ab");
    assert_eq!(calls.load(Ordering::Relaxed), 3, "filtering reads nothing");

    set_path(&mut app, entity, "sub/");
    assert_eq!(calls.load(Ordering::Relaxed), 4, "sub/ holds one file");
}

const CURSOR: &str = "» ";

fn list_cursor(app: &bevy_app::App, list: bevy_ecs::entity::Entity) -> Option<&Line<'static>> {
    app.world()
        .get::<ListBoxCursor>(list)
        .map(|cursor| &cursor.0)
}

#[test]
fn a_cursor_spawned_on_the_picker_dresses_its_list() {
    let dir = scratch();
    let mut app = app();
    let entity = app
        .world_mut()
        .spawn((
            file_picker(dir.path()),
            UiArea::Fixed(Rect::new(0, 0, support::COLS, support::ROWS)),
            ListBoxCursor(Line::from(CURSOR)),
        ))
        .id();
    focus(&mut app, entity);
    app.update();

    assert!(
        rows(&app).iter().any(|row| row.starts_with(CURSOR)),
        "{:?}",
        rows(&app)
    );
    let list = list_of(&app, entity);
    assert_eq!(list_cursor(&app, list), Some(&Line::from(CURSOR)));
}

#[test]
fn look_given_to_a_live_picker_reaches_its_list() {
    let dir = scratch();
    let mut app = app();
    let entity = spawn_picker(&mut app, dir.path());
    let list = list_of(&app, entity);
    let stripe = Style::new().bg(Color::Blue);
    app.world_mut().entity_mut(entity).insert((
        ListBoxStripe(stripe),
        ListBoxSelectionMarker,
        ListBoxCursor(Line::from(CURSOR)),
    ));
    app.update();
    app.world_mut()
        .entity_mut(entity)
        .insert(ListBoxCursor(Line::from("- ")));
    app.update();

    let world = app.world();
    assert_eq!(
        world.get::<ListBoxStripe>(list).map(|stripe| stripe.0),
        Some(stripe)
    );
    assert!(world.get::<ListBoxSelectionMarker>(list).is_some());
    assert_eq!(list_cursor(&app, list), Some(&Line::from("- ")));
}

#[test]
fn a_picker_added_to_a_dressed_entity_dresses_its_list() {
    let dir = scratch();
    let mut app = app();
    let entity = app
        .world_mut()
        .spawn((
            UiArea::Fixed(Rect::new(0, 0, support::COLS, support::ROWS)),
            ListBoxCursor(Line::from(CURSOR)),
        ))
        .id();
    app.update();
    app.world_mut()
        .entity_mut(entity)
        .insert(file_picker(dir.path()));
    app.update();

    let list = list_of(&app, entity);
    assert_eq!(list_cursor(&app, list), Some(&Line::from(CURSOR)));
}
