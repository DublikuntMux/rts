mod camera;
mod crash;
mod effects;
mod font;
mod game;
mod hosted_server;
mod hud;
mod input;
mod library;
mod locale;
mod map;
mod menu;
mod pause_menu;
mod preview;
mod rally_flag;
mod server_assets;
mod session;
mod settings;
mod skirmish;
#[cfg(any(target_os = "android", test))]
mod soft_keyboard;
mod storage;
mod units;

use bevy::{app::PanicHandlerPlugin, image::ImagePlugin, log::LogPlugin, prelude::*};
use rts_assets::{AssetBundle, BundledAssetPlugin, DataPlugin};

use crate::{
    camera::RtsCameraPlugin, crash::CrashReport, font::GameFont, game::GamePlugin, hud::HudPlugin,
    input::SelectionPlugin, library::Library, locale::LocalePlugin, map::MapPlugin,
    menu::MenuPlugin, pause_menu::PauseMenuPlugin, session::SessionPlugin,
    settings::SettingsPlugin, units::UnitsPlugin,
};

/// Starts the game.
///
/// # Panics
///
/// Panics if the asset pack is missing or corrupt.
pub fn run() {
    let mut app = App::new();
    app.add_plugins(PanicHandlerPlugin);
    // Keep Bevy's platform hook while also capturing asset-loading and plugin-build panics.
    crash::install();
    rts_assets::with_bundle(move |bundle| {
        build_app(&mut app, bundle);
        app.run();
    });
}

fn build_app(app: &mut App, bundle: AssetBundle) {
    app.insert_resource(CrashReport::load())
        .add_plugins(BundledAssetPlugin::new(bundle))
        .add_plugins(
            DefaultPlugins
                .build()
                .disable::<PanicHandlerPlugin>()
                .set(ImagePlugin::default_nearest())
                .set(LogPlugin {
                    custom_layer: |_| Some(crash::log_layer()),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "RTS".into(),
                        name: Some("cudzinec.rts".into()),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins((
            DataPlugin,
            GamePlugin,
            MapPlugin,
            UnitsPlugin,
            rally_flag::RallyFlagPlugin,
            effects::EffectsPlugin,
            RtsCameraPlugin,
            SelectionPlugin,
            HudPlugin,
            skirmish::SkirmishPlugin,
            SessionPlugin,
            SettingsPlugin,
            LocalePlugin,
            MenuPlugin,
            PauseMenuPlugin,
        ))
        .init_resource::<Library>()
        .init_resource::<GameFont>()
        .init_resource::<hosted_server::HostedServer>()
        .init_resource::<server_assets::ServerAssets>();
    #[cfg(target_os = "android")]
    app.add_plugins(soft_keyboard::SoftKeyboardPlugin);
}
