//! Block Studio: editor part 3D mini untuk Android.

mod camera;
mod geometry;
mod model;
mod scene;
mod ui;

use bevy::prelude::*;
use bevy::window::WindowMode;
use bevy_egui::EguiPlugin;

#[bevy_main]
fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                resizable: false,
                mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin)
        .insert_resource(ClearColor(Color::srgb(0.45, 0.65, 0.85)))
        .insert_resource(AmbientLight {
            color: Color::WHITE,
            brightness: 350.0,
        })
        .insert_resource(camera::ViewArea(Rect::new(0.0, 0.0, 0.0, 0.0)))
        .init_resource::<camera::Tool>()
        .init_resource::<scene::Selection>()
        .init_resource::<scene::Status>()
        .add_event::<scene::EditorAction>()
        .add_systems(Startup, (scene::setup_scene, camera::setup_camera))
        .add_systems(
            Update,
            (
                ui::editor_ui,
                camera::touch_controls,
                scene::apply_actions,
                scene::sync_parts,
                scene::draw_guides,
                scene::autosave,
            )
                .chain(),
        )
        .run();
}
