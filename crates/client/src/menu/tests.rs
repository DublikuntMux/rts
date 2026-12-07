use bevy::{
    input_focus::{InputFocus, InputFocusVisible},
    scene::ScenePlugin,
    state::app::StatesPlugin,
    window::WindowResolution,
};
use rts_assets::Graphics;
use rts_net::{LobbySlot, MatchSetup, Replay};

use super::*;
use crate::{
    crash::CrashReport,
    game::{AppState, CatalogMap},
    storage::tests::temporary_store,
};

fn setup(map: &str) -> MatchSetup {
    let map = match map {
        "crossroads" => include_str!("../../../../assets/maps/crossroads.map.ron"),
        "frontier" => include_str!("../../../../assets/maps/frontier.map.ron"),
        _ => include_str!("../../../../assets/maps/proving_grounds.map.ron"),
    };
    let players = u8::try_from(rts_base::MapData::from_ron(map).unwrap().players.len()).unwrap();
    MatchSetup {
        rules: include_str!("../../../../assets/data/core.rules.ron").into(),
        map: map.into(),
        seed: 0,
        players,
    }
}

fn catalog() -> MapCatalog {
    MapCatalog(
        [
            ("Crossroads", "crossroads"),
            ("Proving Grounds", "proving_grounds"),
            ("Frontier", "frontier"),
        ]
        .into_iter()
        .map(|(name, file)| CatalogMap {
            name: name.into(),
            setup: setup(file),
            preview: Handle::default(),
            skirmish: file == "frontier",
        })
        .collect(),
    )
}

fn app(width: u32) -> App {
    app_with(width, None)
}

fn app_with(width: u32, crash: Option<CrashReport>) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        AssetPlugin::default(),
        ScenePlugin,
    ))
    .init_asset::<Image>()
    .init_asset::<Font>()
    .insert_state(AppState::Menu)
    .insert_resource(catalog())
    .insert_resource(Library::new(temporary_store("menu")))
    .insert_resource(crash.unwrap_or_default())
    .insert_resource(
        Graphics::from_ron(include_str!("../../../../assets/data/client.graphics.ron")).unwrap(),
    )
    .init_resource::<Settings>()
    .init_resource::<SessionStatus>()
    .init_resource::<UiScale>()
    .init_resource::<InputFocus>()
    .init_resource::<InputFocusVisible>()
    .init_resource::<ButtonInput<KeyCode>>()
    .init_resource::<SentActions>()
    .add_message::<SessionAction>()
    .add_systems(Last, capture_session_actions)
    .add_plugins(MenuPlugin);
    let mut window = Window {
        resolution: WindowResolution::new(width, 720),
        ..default()
    };
    window.focused = true;
    app.world_mut().spawn((window, PrimaryWindow));
    settle(&mut app);
    app
}

fn settle(app: &mut App) {
    for _ in 0..4 {
        app.update();
    }
}

fn act(app: &mut App, action: Action) {
    app.world_mut().write_message(action);
    settle(app);
}

#[test]
fn native_and_browser_fields_share_form_and_validated_name_storage() {
    let mut form = MenuForm::default();
    let mut settings = Settings::default();
    store_field_value(
        Field::Url,
        "quic://example.test:9001".into(),
        &mut form,
        &mut settings,
    );
    store_field_value(Field::Code, "ABC123".into(), &mut form, &mut settings);
    store_field_value(Field::Name, "Лея 👩".into(), &mut form, &mut settings);
    assert_eq!(form.url, "quic://example.test:9001");
    assert_eq!(form.code, "ABC123");
    assert_eq!(form.name.as_deref(), Some("Лея 👩"));
    assert_eq!(settings.name, "Лея 👩");
    store_field_value(Field::Name, " invalid ".into(), &mut form, &mut settings);
    assert_eq!(form.name.as_deref(), Some(" invalid "));
    assert_eq!(settings.name, "Лея 👩");
}

fn texts(app: &mut App) -> Vec<String> {
    app.world_mut()
        .query::<&Text>()
        .iter(app.world())
        .map(|text| text.0.clone())
        .collect()
}

#[track_caller]
fn assert_shows(app: &mut App, expected: &[&str]) {
    let texts = texts(app);
    for wanted in expected {
        assert!(
            texts.iter().any(|text| text.contains(wanted)),
            "missing {wanted:?} in {texts:?}"
        );
    }
    // One page at a time, and nothing left over from earlier pages.
    let pages = app
        .world_mut()
        .query_filtered::<&Children, With<PageHost>>()
        .single(app.world())
        .unwrap()
        .len();
    assert_eq!(pages, 1);
    let roots = app
        .world_mut()
        .query_filtered::<Entity, (With<Node>, Without<ChildOf>)>()
        .iter(app.world())
        .count();
    assert_eq!(roots, 1, "only the menu root is a top-level node");
}

fn status(app: &mut App) -> Mut<'_, SessionStatus> {
    app.world_mut().resource_mut::<SessionStatus>()
}

#[derive(Resource, Default)]
struct SentActions(Vec<SessionAction>);

fn capture_session_actions(
    mut messages: MessageReader<SessionAction>,
    mut actions: ResMut<SentActions>,
) {
    // Tests let the UI settle for several frames, which can expire unread messages.
    actions.0.extend(messages.read().cloned());
}

fn sent(app: &mut App) -> Vec<SessionAction> {
    std::mem::take(&mut app.world_mut().resource_mut::<SentActions>().0)
}

fn lobby(ready: bool) -> Lobby {
    Lobby {
        code: "AAAAAA".into(),
        player: 1,
        public: false,
        slots: vec![
            Some(LobbySlot {
                name: "Ada".into(),
                ready: true,
            }),
            Some(LobbySlot {
                name: "Grace".into(),
                ready,
            }),
        ],
    }
}

#[test]
fn a_stored_crash_report_is_offered_for_export() {
    let report = "RTS crash report\n\
                  \n\
                  Time: 2026-10-13 00:00:00 UTC\n\
                  Panic: index out of bounds\n\
                  Location: src/game.rs:112:5\n";
    let mut app = app_with(1280, Some(CrashReport::for_test(report)));
    assert_shows(
        &mut app,
        &[
            "The game closed unexpectedly",
            "Time: 2026-10-13 00:00:00 UTC",
            "Panic: index out of bounds",
            "Export report",
            "Discard",
        ],
    );
    act(&mut app, Action::DiscardCrash);
    assert!(app.world().resource::<Menu>().dialog.is_none());
    assert!(app.world().resource::<CrashReport>().pending().is_none());
    assert_shows(&mut app, &["Your next move"]);
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one walk through every page and dialog"
)]
fn every_page_and_dialog_spawns_on_wide_and_compact_screens() {
    for (width, compact) in [(1280, false), (600, true)] {
        let mut app = app(width);
        assert_eq!(app.world().resource::<Menu>().compact, compact);
        assert_shows(&mut app, &["Your next move", "New game", "Frontier"]);
        assert_shows(
            &mut app,
            if compact {
                &["Solo", "Online", "Back"]
            } else {
                &["Singleplayer", "Multiplayer"]
            },
        );

        act(&mut app, Action::OpenNewGame);
        assert_shows(
            &mut app,
            &[
                "Select map",
                "Selected: Frontier",
                "Start skirmish",
                "Crossroads",
                "Sandbox · 40×40 tiles",
            ],
        );
        act(&mut app, Action::SelectMap(1));
        assert_shows(&mut app, &["Selected: Proving Grounds"]);
        act(&mut app, Action::StartGame);

        let replay = rts_net::Recording::Match(Replay::new(setup("crossroads")).unwrap());
        app.world_mut()
            .resource_mut::<Library>()
            .add(crate::library::Shelf::Saves, &replay, None)
            .unwrap();
        act(&mut app, Action::Back);
        act(&mut app, Action::OpenLoadGame);
        assert_shows(
            &mut app,
            &["Load game", "Save 01", "Crossroads · 0:00", "Load save"],
        );
        act(
            &mut app,
            Action::ToggleDropdown(Dropdown::Map(Shelf::Saves)),
        );
        assert_shows(&mut app, &["All maps"]);
        act(&mut app, Action::Delete(Shelf::Saves));
        assert_shows(&mut app, &["Delete Save 01?", "This cannot be undone."]);
        act(&mut app, Action::CloseDialog);

        act(&mut app, Action::Section(Section::Multiplayer));
        assert_shows(&mut app, &["Connect to a server", "Server address"]);
        status(&mut app).server = Server::Failed {
            url: "quic://down:9001".into(),
            reason: "Connection refused.".into(),
        };
        settle(&mut app);
        assert_shows(
            &mut app,
            &["Could not connect to quic://down:9001. Connection refused."],
        );
        status(&mut app).server = Server::Connecting {
            url: "quic://up:9001".into(),
        };
        settle(&mut app);
        assert_shows(&mut app, &["Connecting…", "quic://up:9001"]);
        {
            let mut status = status(&mut app);
            status.server = Server::Connected {
                url: "quic://up:9001".into(),
            };
            status.rooms = vec![RoomInfo {
                code: "BBBBBB".into(),
                host: "Alpha".into(),
                map: "Crossroads".into(),
                players: 1,
                capacity: 4,
            }];
        }
        settle(&mut app);
        assert_shows(
            &mut app,
            &[
                "Server: up:9001",
                "Alpha's room",
                "1/4 players · Crossroads",
                "Join room",
            ],
        );
        for (dialog, title) in [
            (Action::OpenJoinByCode, "Join room with invite code"),
            (Action::OpenCreateRoom, "Create room"),
        ] {
            act(&mut app, dialog);
            assert_shows(&mut app, &[title]);
            act(&mut app, Action::Back);
            assert!(app.world().resource::<Menu>().dialog.is_none());
        }
        status(&mut app).lobby = Some(lobby(false));
        settle(&mut app);
        assert_shows(
            &mut app,
            &[
                "Room: Ada's room",
                "Invite AAAAAA",
                "Ada (host)",
                "Grace (you)",
                "Not ready",
            ],
        );
        act(&mut app, Action::LeaveRoom);
        assert_shows(&mut app, &["Leave this room?", "You can rejoin"]);
        act(&mut app, Action::CloseDialog);

        status(&mut app).has_replay = true;
        act(&mut app, Action::Section(Section::Replays));
        assert_shows(&mut app, &["Replay browser", "Last match", "Watch replay"]);
        act(&mut app, Action::Section(Section::Settings));
        assert_shows(&mut app, &["Player name", "Interface scale", "125%"]);
    }
}

#[test]
fn actions_follow_session_state_and_send_session_actions() {
    let mut app = app(1280);
    let _ = sent(&mut app);

    act(&mut app, Action::OpenNewGame);
    act(&mut app, Action::SelectMap(1));
    assert_eq!(
        app.world().resource::<Menu>().difficulty,
        Difficulty::Normal,
        "new skirmishes default to Normal"
    );
    app.world_mut().write_message(Action::StartGame);
    app.update();
    assert_eq!(
        sent(&mut app),
        [SessionAction::NewGame {
            map: 1,
            difficulty: Difficulty::Normal
        }]
    );
    act(&mut app, Action::SelectDifficulty(Difficulty::Hard));
    app.world_mut().write_message(Action::StartGame);
    app.update();
    assert_eq!(
        sent(&mut app),
        [SessionAction::NewGame {
            map: 1,
            difficulty: Difficulty::Hard
        }]
    );

    // Joining needs a connection and a complete invite code.
    act(&mut app, Action::Section(Section::Multiplayer));
    app.world_mut().resource_mut::<MenuForm>().code = "ABC12".into();
    app.world_mut().write_message(Action::JoinByCode);
    app.update();
    assert_eq!(sent(&mut app), []);
    status(&mut app).server = Server::Connected {
        url: "quic://up:9001".into(),
    };
    app.world_mut().resource_mut::<MenuForm>().code = "ABC123".into();
    app.world_mut().resource_mut::<Settings>().name = "Ada".into();
    app.world_mut().write_message(Action::JoinByCode);
    app.update();
    assert_eq!(
        sent(&mut app),
        [SessionAction::JoinRoom {
            name: "Ada".into(),
            code: "ABC123".into()
        }]
    );

    // In a room: Ready toggles, Start waits for everyone, and Back asks before leaving.
    status(&mut app).lobby = Some(lobby(false));
    settle(&mut app);
    app.world_mut().write_message(Action::ToggleReady);
    app.world_mut().write_message(Action::StartMatch);
    app.update();
    assert_eq!(sent(&mut app), [SessionAction::SetReady(true)]);
    app.world_mut().write_message(Action::Back);
    app.update();
    assert_eq!(
        app.world().resource::<Menu>().dialog,
        Some(Dialog::Confirm(Confirm::LeaveRoom))
    );
    app.world_mut().write_message(Action::Confirm);
    app.update();
    assert_eq!(sent(&mut app), [SessionAction::LeaveRoom]);

    // A lobby or a lost connection closes the join and create dialogs.
    status(&mut app).lobby = None;
    act(&mut app, Action::OpenCreateRoom);
    status(&mut app).server = Server::Offline;
    settle(&mut app);
    assert!(app.world().resource::<Menu>().dialog.is_none());
}

#[test]
fn successful_connections_become_the_recent_server() {
    let mut app = app(1280);
    status(&mut app).server = Server::Connected {
        url: "quic://10.0.0.2:9001".into(),
    };
    settle(&mut app);
    assert_eq!(
        app.world().resource::<Settings>().recent_server.as_deref(),
        Some("quic://10.0.0.2:9001")
    );
    status(&mut app).server = Server::Offline;
    act(&mut app, Action::Section(Section::Multiplayer));
    act(&mut app, Action::UseRecentServer);
    assert_eq!(
        app.world().resource::<MenuForm>().url,
        "quic://10.0.0.2:9001"
    );
    let field = app
        .world_mut()
        .query::<(&Field, &EditableText)>()
        .iter(app.world())
        .find(|(field, _)| **field == Field::Url)
        .map(|(_, text)| text.value().to_string());
    assert_eq!(field.as_deref(), Some("quic://10.0.0.2:9001"));
}

#[test]
fn leaving_a_live_match_asks_first() {
    let mut app = app(1280);
    app.world_mut().resource_mut::<PauseMenu>().open = true;
    let _ = sent(&mut app);
    {
        let mut status = status(&mut app);
        status.running = true;
        status.kind = MatchKind::Solo;
    }
    app.world_mut()
        .write_message(Action::Game(SessionAction::Leave));
    app.update();
    assert_eq!(sent(&mut app), []);
    assert_eq!(
        app.world().resource::<Menu>().dialog,
        Some(Dialog::Confirm(Confirm::LeaveMatch))
    );
    app.world_mut().write_message(Action::Confirm);
    app.update();
    assert_eq!(sent(&mut app), [SessionAction::Leave]);

    // Finished replays and stopped matches leave at once.
    status(&mut app).kind = MatchKind::Playback;
    app.world_mut()
        .write_message(Action::Game(SessionAction::Leave));
    app.update();
    assert_eq!(sent(&mut app), [SessionAction::Leave]);
}

#[test]
fn restarting_an_active_solo_match_requires_confirmation() {
    use crate::pause_menu::PauseMenuPlugin;
    use bevy::ui_widgets::Activate;

    let mut app = app(1280);
    app.add_plugins(PauseMenuPlugin);
    status(&mut app).running = true;
    status(&mut app).kind = MatchKind::Solo;
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    settle(&mut app);
    act(&mut app, Action::TogglePause);

    let restart_button = |app: &mut App| {
        app.world_mut()
            .query_filtered::<(Entity, &Action, &Node), Without<InteractionDisabled>>()
            .iter(app.world())
            .find(|(_, action, node)| {
                **action == Action::Game(SessionAction::Restart) && node.display != Display::None
            })
            .map(|(id, _, _)| id)
    };
    let activate_restart = |app: &mut App| {
        let entity = restart_button(app).unwrap();
        app.world_mut().trigger(Activate { entity });
        settle(app);
    };

    activate_restart(&mut app);
    assert_eq!(sent(&mut app), []);
    assert_eq!(
        app.world().resource::<Menu>().dialog,
        Some(Dialog::Confirm(Confirm::RestartMatch))
    );
    act(&mut app, Action::CloseDialog);
    assert_eq!(sent(&mut app), []);
    assert!(app.world().resource::<PauseMenu>().open);

    activate_restart(&mut app);
    act(&mut app, Action::Confirm);
    assert_eq!(sent(&mut app), [SessionAction::Restart]);

    status(&mut app).result = Some(crate::session::MatchResult::Victory);
    settle(&mut app);
    activate_restart(&mut app);
    assert_eq!(sent(&mut app), [SessionAction::Restart]);
    assert!(app.world().resource::<Menu>().dialog.is_none());

    status(&mut app).result = None;
    status(&mut app).stopped = true;
    settle(&mut app);
    activate_restart(&mut app);
    assert_eq!(sent(&mut app), [SessionAction::Restart]);
    assert!(app.world().resource::<Menu>().dialog.is_none());

    for kind in [MatchKind::Online, MatchKind::Playback] {
        status(&mut app).kind = kind;
        for result in [None, Some(crate::session::MatchResult::Victory)] {
            status(&mut app).result = result;
            settle(&mut app);
            assert_eq!(restart_button(&mut app), None);
        }
    }
}

#[test]
fn disabling_a_pressed_button_clears_its_press_before_reenabling() {
    let mut app = app(1280);
    let button = app
        .world_mut()
        .spawn((bevy::ui_widgets::Button, bevy::ui::Pressed))
        .id();
    app.world_mut()
        .entity_mut(button)
        .insert(InteractionDisabled);
    app.world_mut().flush();
    assert!(app.world().get::<bevy::ui::Pressed>(button).is_none());
    app.world_mut()
        .entity_mut(button)
        .remove::<InteractionDisabled>();
    assert!(app.world().get::<bevy::ui::Pressed>(button).is_none());
}

#[test]
fn only_full_replays_spawn_a_fog_switch() {
    use crate::{font::GameFont, game::Match, pause_menu::PauseMenuPlugin};
    use bevy::ui_widgets::Activate;
    use rts_base::PlayerId;

    let mut app = app(1280);
    app.add_plugins(PauseMenuPlugin)
        .insert_resource(GameFont(Handle::default()));
    let sim = setup("frontier").simulation().unwrap();
    app.insert_resource(Match::full_replay(sim, PlayerId(0)));
    status(&mut app).kind = MatchKind::Playback;
    status(&mut app).running = true;
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    settle(&mut app);

    let toggle = app
        .world_mut()
        .query::<(Entity, &Name)>()
        .iter(app.world())
        .find(|(_, name)| name.as_str() == "Replay fog")
        .unwrap()
        .0;
    assert!(texts(&mut app).contains(&"Hide fog of war".to_owned()));
    app.world_mut().trigger(Activate { entity: toggle });
    settle(&mut app);
    assert_eq!(sent(&mut app), [SessionAction::ToggleReplayFog]);
    app.world_mut().resource_mut::<Match>().toggle_replay_fog();
    settle(&mut app);
    assert!(app.world().resource::<Match>().view.intro().fog_disabled);
    assert!(texts(&mut app).contains(&"Show fog of war".to_owned()));

    app.world_mut().resource_mut::<PauseMenu>().open = true;
    settle(&mut app);
    assert_eq!(
        app.world().get::<Node>(toggle).unwrap().display,
        Display::None
    );
    app.world_mut().trigger(Activate { entity: toggle });
    settle(&mut app);
    assert_eq!(sent(&mut app), []);
    assert!(app.world().resource::<Match>().view.intro().fog_disabled);
}

#[test]
fn phone_replays_put_play_skip_and_full_replay_fog_in_the_pause_panel() {
    use crate::{
        font::GameFont,
        game::Match,
        pause_menu::PauseMenuPlugin,
        session::{ReplaySkip, ReplayTimeline},
    };
    use bevy::ui_widgets::Activate;
    use rts_base::PlayerId;

    let mut app = app(400);
    app.add_plugins(PauseMenuPlugin)
        .insert_resource(GameFont(Handle::default()));
    let sim = setup("frontier").simulation().unwrap();
    app.insert_resource(Match::full_replay(sim, PlayerId(0)));
    status(&mut app).kind = MatchKind::Playback;
    status(&mut app).running = true;
    status(&mut app).replay = Some(ReplayTimeline {
        start: 60,
        tick: 150,
        end: 560,
        seeking: false,
        fog_disabled: Some(false),
    });
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    settle(&mut app);

    let display = |app: &mut App, label: &str| {
        app.world_mut()
            .query::<(&Name, &Node)>()
            .iter(app.world())
            .find(|(name, _)| name.as_str() == label)
            .unwrap()
            .1
            .display
    };
    assert_eq!(display(&mut app, "Replay fog"), Display::None);
    assert_eq!(display(&mut app, "Replay controls"), Display::None);
    act(&mut app, Action::TogglePause);
    assert_eq!(display(&mut app, "Replay controls"), Display::Flex);
    assert!(texts(&mut app).contains(&"0:04 / 0:25".into()));
    let activate = |app: &mut App, expected: &Action| {
        let button = app
            .world_mut()
            .query_filtered::<(Entity, &Action, &Node), Without<InteractionDisabled>>()
            .iter(app.world())
            .find(|(_, action, node)| *action == expected && node.display != Display::None)
            .unwrap()
            .0;
        app.world_mut().trigger(Activate { entity: button });
        settle(app);
    };
    for action in [
        SessionAction::SkipReplay(ReplaySkip::Backward),
        SessionAction::SkipReplay(ReplaySkip::Forward),
        SessionAction::ToggleReplayFog,
    ] {
        activate(&mut app, &Action::Game(action.clone()));
        assert_eq!(sent(&mut app), [action]);
    }
    status(&mut app).replay.as_mut().unwrap().fog_disabled = None;
    settle(&mut app);
    act(&mut app, Action::Game(SessionAction::ToggleReplayFog));
    assert_eq!(sent(&mut app), []);
    act(&mut app, Action::Resume);
    assert_eq!(display(&mut app, "Replay controls"), Display::None);
    assert!(!app.world().resource::<PauseMenu>().open);

    status(&mut app).stopped = true;
    status(&mut app).result = Some(crate::session::MatchResult::Victory);
    settle(&mut app);
    activate(&mut app, &Action::TogglePause);
    assert_eq!(display(&mut app, "Replay controls"), Display::Flex);
    assert_eq!(display(&mut app, "Play"), Display::None);
    assert_eq!(display(&mut app, "Close"), Display::Flex);
    activate(&mut app, &Action::Resume);
    assert_eq!(display(&mut app, "Replay controls"), Display::None);
    assert!(status(&mut app).stopped);
}

#[test]
fn browse_filters_orders_and_keeps_a_valid_selection() {
    let record = |id: &str, map: &str, saved_at| Record {
        id: id.into(),
        meta: crate::library::RecordMeta {
            name: id.into(),
            map: map.into(),
            players: 2,
            ticks: 0,
            saved_at,
            setup: setup("proving_grounds"),
            difficulty: None,
        },
    };
    let records = [
        record("c", "Crossroads", 3),
        record("b", "Proving Grounds", 2),
        record("a", "Crossroads", 1),
    ];
    let mut browse = Browse::default();
    let ids = |browse: &Browse| -> Vec<String> {
        browse
            .filter(&records)
            .iter()
            .map(|record| record.id.clone())
            .collect()
    };
    assert_eq!(ids(&browse), ["c", "b", "a"]);
    browse.oldest_first = true;
    browse.map = Some("Crossroads".into());
    assert_eq!(ids(&browse), ["a", "c"]);

    select_first(&mut browse, &records, false);
    assert_eq!(browse.selected, Some(ReplayPick::Stored("a".into())));
    browse.selected = Some(ReplayPick::Stored("b".into()));
    select_first(&mut browse, &records, false);
    assert_eq!(browse.selected, Some(ReplayPick::Stored("a".into())));
    browse.selected = Some(ReplayPick::Last);
    select_first(&mut browse, &records, true);
    assert_eq!(
        browse.selected,
        Some(ReplayPick::Stored("a".into())),
        "the last match is not listed under a map filter"
    );
    browse.map = None;
    browse.selected = None;
    select_first(&mut browse, &records, true);
    assert_eq!(browse.selected, Some(ReplayPick::Last));
    select_first(&mut browse, &[], false);
    assert_eq!(browse.selected, None);
}

#[test]
fn form_validates_addresses_and_codes() {
    let mut form = MenuForm::default();
    assert!(form.url_valid());
    for (url, valid) in [
        (" quic:// ", false),
        ("http://host", false),
        ("ws://host:9001", false),
        (" quic://relay.example:9001 ", true),
        ("relay.example:9001", true),
    ] {
        form.url = url.into();
        assert_eq!(form.url_valid(), valid, "{url}");
    }
    for (code, valid) in [("K7Q2PX", true), ("K7Q2P", false), ("k7q2px", false)] {
        form.code = code.into();
        assert_eq!(form.code_valid(), valid, "{code}");
    }
}

#[test]
fn pause_menu_escape_resume_and_leave_confirmation_preserve_selection() {
    use crate::{
        input::Selection,
        pause_menu::{PauseMenu, PauseMenuPlugin},
    };
    use rts_base::UnitId;
    use std::collections::BTreeSet;

    let mut app = app(1280);
    app.add_plugins(PauseMenuPlugin)
        .insert_resource(Selection {
            units: BTreeSet::from([UnitId(0)]),
            touch_mode: false,
        })
        .insert_resource(Targeting::None);
    {
        let mut status = status(&mut app);
        status.running = true;
        status.kind = MatchKind::Solo;
        status.has_replay = true;
    }
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    settle(&mut app);
    let escape = |app: &mut App| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    };
    *app.world_mut().resource_mut::<Targeting>() = Targeting::Move;
    escape(&mut app);
    assert_eq!(*app.world().resource::<Targeting>(), Targeting::None);
    assert!(!app.world().resource::<PauseMenu>().open);
    escape(&mut app);
    assert!(app.world().resource::<PauseMenu>().open);
    assert_eq!(
        app.world().resource::<Selection>().units,
        BTreeSet::from([UnitId(0)])
    );
    let visible = texts(&mut app);
    for label in [
        "Resume",
        "Save game",
        "Save replay",
        "Leave",
        "Game paused.",
    ] {
        assert!(visible.iter().any(|text| text == label), "missing {label}");
    }
    for action in [SessionAction::SaveGame, SessionAction::SaveReplay] {
        app.world_mut().write_message(Action::Game(action.clone()));
        app.update();
        assert_eq!(sent(&mut app), [action]);
    }
    act(&mut app, Action::Game(SessionAction::Leave));
    assert!(app.world().resource::<Menu>().dialog.is_some());
    escape(&mut app);
    assert!(app.world().resource::<Menu>().dialog.is_none());
    assert!(app.world().resource::<PauseMenu>().open);
    escape(&mut app);
    assert!(!app.world().resource::<PauseMenu>().open);
    act(&mut app, Action::TogglePause);
    assert!(app.world().resource::<PauseMenu>().open);
    act(&mut app, Action::Resume);
    assert!(!app.world().resource::<PauseMenu>().open);
    status(&mut app).kind = MatchKind::Online;
    act(&mut app, Action::TogglePause);
    assert!(
        texts(&mut app)
            .iter()
            .any(|text| text == "Online match continues while this menu is open.")
    );
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Menu);
    settle(&mut app);
    assert!(!app.world().resource::<PauseMenu>().open);
}

#[test]
fn closed_pause_menu_clears_focus_and_ignores_hidden_actions() {
    use crate::pause_menu::PauseMenuPlugin;
    use bevy::ui_widgets::Activate;
    let mut app = app(1280);
    app.add_plugins(PauseMenuPlugin);
    status(&mut app).running = true;
    status(&mut app).kind = MatchKind::Solo;
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::InGame);
    settle(&mut app);
    act(&mut app, Action::TogglePause);
    let save = app
        .world_mut()
        .query::<(Entity, &Action)>()
        .iter(app.world())
        .find(|(_, action)| **action == Action::Game(SessionAction::SaveGame))
        .unwrap()
        .0;
    app.world_mut()
        .resource_mut::<InputFocus>()
        .set(save, bevy::input_focus::FocusCause::Navigated);
    app.world_mut().trigger(Activate { entity: save });
    settle(&mut app);
    assert_eq!(sent(&mut app), [SessionAction::SaveGame]);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Escape);
    app.update();
    assert!(app.world().resource::<InputFocus>().get().is_none());
    assert!(!app.world().resource::<PauseMenu>().open);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    // Simulate activation that was dispatched before focus was cleared.
    app.world_mut().trigger(Activate { entity: save });
    act(&mut app, Action::Game(SessionAction::Leave));
    assert_eq!(sent(&mut app), []);
    assert!(app.world().resource::<Menu>().dialog.is_none());
}

#[test]
fn switching_language_rebuilds_menu_immediately() {
    let mut app = app(1280);
    let uk =
        rts_assets::LocaleData::parse_str(include_str!("../../../../assets/locales/uk.lang.ron"))
            .unwrap();
    app.world_mut()
        .resource_mut::<Localization>()
        .register_bundled(uk);
    act(&mut app, Action::Section(Section::Settings));
    app.world_mut().resource_mut::<Menu>().notice = Some(("status.deleted".into(), false));
    settle(&mut app);
    assert_shows(
        &mut app,
        &["Settings", "Language", "English", "Українська", "Deleted."],
    );
    act(&mut app, Action::SetLanguage("uk".into()));
    assert_eq!(app.world().resource::<Settings>().language, "uk");
    // A notice on screen follows the language too.
    assert_shows(
        &mut app,
        &[
            "Налаштування",
            "Мова",
            "Одиночна гра",
            "Мережева гра",
            "Видалено.",
        ],
    );
    act(&mut app, Action::Section(Section::Singleplayer));
    assert_shows(&mut app, &["Твій наступний хід", "Нова гра"]);
}

#[test]
fn gui_can_host_server_connect_and_stop() {
    let mut app = app(1280);
    act(&mut app, Action::Section(Section::Multiplayer));
    assert_shows(&mut app, &["Join server", "Host server"]);

    act(&mut app, Action::OnlineTab(OnlineTab::Host));
    assert_shows(
        &mut app,
        &[
            "Host a server",
            "Bind address (UDP)",
            "Random frontier",
            "Fog of war on",
            "Fog of war off",
            "Host & connect",
            "Start server",
        ],
    );

    app.world_mut().resource_mut::<MenuForm>().host_bind = "127.0.0.1:0".into();
    act(&mut app, Action::SelectHostMap(Some(0)));
    act(&mut app, Action::SetHostFog(false));
    act(&mut app, Action::StartHostedServer);

    let info = app
        .world()
        .resource::<crate::hosted_server::HostedServer>()
        .info()
        .cloned()
        .expect("embedded server should be running");
    assert_eq!(info.map_name, "Crossroads");
    assert!(!info.fog_of_war);
    assert_shows(
        &mut app,
        &[
            "Hosting",
            &info.share_url,
            "Connect to my server",
            "Stop server",
        ],
    );

    let _ = sent(&mut app);
    app.world_mut().write_message(Action::ConnectHostedServer);
    app.update();
    assert_eq!(
        sent(&mut app),
        [SessionAction::Connect {
            url: info.local_url.clone(),
        }]
    );

    act(&mut app, Action::StopHostedServer);
    assert!(
        !app.world()
            .resource::<crate::hosted_server::HostedServer>()
            .is_running()
    );
}
