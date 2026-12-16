//! Mode Play: karakter, joystick, tombol lompat, dan kamera yang mengikuti.

use crate::camera::Orbit;
use crate::physics::{step, Body, Collider};
use crate::scene::{rotation_of, Part};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::{egui, EguiContexts};
use std::collections::HashMap;

const STICK_RADIUS: f32 = 60.0;
const JUMP_RADIUS: f32 = 48.0;

#[derive(Resource, Default, PartialEq, Clone, Copy)]
pub enum Mode {
    #[default]
    Edit,
    Play,
}

#[derive(Component)]
pub struct PlayerModel;

#[derive(Resource)]
pub struct Session {
    body: Body,
    spawn: [f32; 3],
    colliders: Vec<Collider>,
    yaw: f32,
    pitch: f32,
    distance: f32,
    facing: f32,
    /// Jari joystick dan titik awalnya.
    stick: Option<(u64, Vec2)>,
    jump: Option<u64>,
    stop: Option<u64>,
    /// Jari pemutar kamera dan posisi terakhirnya.
    look: HashMap<u64, Vec2>,
}

fn spawn_player(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    position: Vec3,
) {
    let cube = meshes.add(Cuboid::new(1.0, 1.0, 1.0));
    let mut color = |r, g, b| materials.add(Color::srgb_u8(r, g, b));
    let skin = color(245, 200, 150);
    let shirt = color(30, 160, 150);
    let pants = color(50, 60, 90);
    let dark = color(30, 30, 30);
    // (material, posisi dari telapak kaki, ukuran). Wajah menghadap -Z.
    let pieces = [
        (pants.clone(), [-0.2, 0.4, 0.0], [0.35, 0.8, 0.4]),
        (pants, [0.2, 0.4, 0.0], [0.35, 0.8, 0.4]),
        (shirt.clone(), [0.0, 1.15, 0.0], [0.8, 0.7, 0.45]),
        (shirt.clone(), [-0.53, 1.15, 0.0], [0.24, 0.7, 0.35]),
        (shirt, [0.53, 1.15, 0.0], [0.24, 0.7, 0.35]),
        (skin, [0.0, 1.75, 0.0], [0.5, 0.5, 0.5]),
        (dark.clone(), [-0.11, 1.8, -0.26], [0.08, 0.1, 0.03]),
        (dark, [0.11, 1.8, -0.26], [0.08, 0.1, 0.03]),
    ];
    commands
        .spawn((
            PlayerModel,
            Transform::from_translation(position),
            Visibility::default(),
        ))
        .with_children(|parent| {
            for (material, at, size) in pieces {
                parent.spawn((
                    Mesh3d(cube.clone()),
                    MeshMaterial3d(material),
                    Transform::from_translation(Vec3::from_array(at))
                        .with_scale(Vec3::from_array(size)),
                ));
            }
        });
}

/// Mulai atau akhiri sesi bermain saat mode berubah.
#[allow(clippy::too_many_arguments)]
pub fn switch_mode(
    mut commands: Commands,
    mode: Res<Mode>,
    session: Option<Res<Session>>,
    parts: Query<&Part>,
    players: Query<Entity, With<PlayerModel>>,
    mut cameras: Query<(&mut Transform, &Orbit)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok((mut camera, orbit)) = cameras.get_single_mut() else {
        return;
    };
    match (*mode, session.is_some()) {
        (Mode::Play, false) => {
            let colliders: Vec<Collider> = parts
                .iter()
                .map(|part| {
                    let data = &part.0;
                    let rotation = rotation_of(data);
                    Collider {
                        solid: data.shape.solid(),
                        center: data.position,
                        axes: [Vec3::X, Vec3::Y, Vec3::Z].map(|a| (rotation * a).to_array()),
                        half: data.size.map(|s| (s * 0.5).max(0.05)),
                    }
                })
                .collect();
            // Muncul di atas titik yang sedang dilihat di editor.
            let focus = orbit.target();
            let top = colliders
                .iter()
                .filter(|c| {
                    let reach = Vec3::from_array(c.half).length();
                    Vec2::new(c.center[0] - focus.x, c.center[2] - focus.z).length() < reach
                })
                .map(|c| c.center[1] + Vec3::from_array(c.half).length())
                .fold(0.0, f32::max);
            let spawn = [focus.x, top + 1.0, focus.z];
            spawn_player(
                &mut commands,
                &mut meshes,
                &mut materials,
                Vec3::from_array(spawn),
            );
            commands.insert_resource(Session {
                body: Body::at(spawn),
                spawn,
                colliders,
                yaw: orbit.yaw(),
                pitch: 0.35,
                distance: 10.0,
                facing: orbit.yaw(),
                stick: None,
                jump: None,
                stop: None,
                look: HashMap::new(),
            });
        }
        (Mode::Edit, true) => {
            for entity in &players {
                commands.entity(entity).despawn_recursive();
            }
            commands.remove_resource::<Session>();
            *camera = orbit.transform();
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
pub fn play(
    mut mode: ResMut<Mode>,
    session: Option<ResMut<Session>>,
    time: Res<Time>,
    touches: Res<Touches>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut contexts: EguiContexts,
    mut players: Query<&mut Transform, (With<PlayerModel>, Without<Camera3d>)>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    let (Some(mut session), Ok(window)) = (session, windows.get_single()) else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let stop_area = Rect::new(16.0, 16.0, 126.0, 64.0);
    let jump_center = size - Vec2::new(90.0, 90.0);
    let stick_home = Vec2::new(100.0, size.y - 100.0);

    for touch in touches.iter_just_pressed() {
        let (id, at) = (touch.id(), touch.start_position());
        if stop_area.contains(at) {
            session.stop = Some(id);
        } else if at.distance(jump_center) <= JUMP_RADIUS * 1.3 {
            session.jump = Some(id);
        } else if session.stick.is_none() && at.x < size.x * 0.4 {
            session.stick = Some((id, at));
        } else {
            session.look.insert(id, at);
        }
    }

    let held = |id: u64| touches.get_pressed(id).is_some();
    if let Some(id) = session.stop.filter(|id| !held(*id)) {
        session.stop = None;
        if touches.get_released(id).is_some() {
            *mode = Mode::Edit;
            return;
        }
    }
    session.jump = session.jump.filter(|id| held(*id));
    session.stick = session.stick.filter(|(id, _)| held(*id));
    session.look.retain(|id, _| held(*id));

    // Kamera: 1 jari memutar, 2 jari cubit untuk zoom.
    let mut moves: Vec<(u64, Vec2, Vec2)> = session
        .look
        .iter()
        .filter_map(|(id, old)| Some((*id, *old, touches.get_pressed(*id)?.position())))
        .collect();
    moves.sort_by_key(|m| m.0);
    match moves[..] {
        [(_, old, new)] => {
            session.yaw -= (new.x - old.x) * 0.006;
            session.pitch = (session.pitch + (new.y - old.y) * 0.006).clamp(-0.1, 1.4);
        }
        [(_, a_old, a_new), (_, b_old, b_new), ..] => {
            let (before, after) = (a_old.distance(b_old), a_new.distance(b_new));
            if before > 1.0 && after > 1.0 {
                session.distance = (session.distance * before / after).clamp(4.0, 30.0);
            }
        }
        [] => {}
    }
    for (id, _, new) in moves {
        session.look.insert(id, new);
    }

    // Joystick
    let mut push = Vec2::ZERO;
    let mut knob = stick_home;
    let mut base = stick_home;
    if let Some((id, start)) = session.stick {
        if let Some(touch) = touches.get_pressed(id) {
            push = ((touch.position() - start) / STICK_RADIUS).clamp_length_max(1.0);
            base = start;
            knob = start + push * STICK_RADIUS;
        }
    }
    let (sin, cos) = session.yaw.sin_cos();
    let right = Vec2::new(cos, -sin);
    let forward = Vec2::new(-sin, -cos);
    let walk = right * push.x - forward * push.y;

    let jump = session.jump.is_some();
    let Session {
        body,
        colliders,
        spawn,
        ..
    } = &mut *session;
    step(
        body,
        walk.to_array(),
        jump,
        colliders,
        time.delta_secs().min(0.05),
    );
    if body.position[1] < -30.0 {
        *body = Body::at(*spawn);
    }
    if walk.length() > 0.1 {
        session.facing = (-walk.x).atan2(-walk.y);
    }

    let feet = Vec3::from_array(session.body.position);
    if let Ok(mut player) = players.get_single_mut() {
        player.translation = feet;
        player.rotation = Quat::from_rotation_y(session.facing);
    }
    if let Ok(mut camera) = cameras.get_single_mut() {
        let target = feet + Vec3::Y * 1.6;
        let rotation = Quat::from_euler(EulerRot::YXZ, session.yaw, -session.pitch, 0.0);
        *camera = Transform::from_translation(target + rotation * Vec3::Z * session.distance)
            .looking_at(target, Vec3::Y);
    }

    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("play_controls"),
    ));
    let point = |v: Vec2| egui::pos2(v.x, v.y);
    let shade = egui::Color32::from_black_alpha(90);
    let light = egui::Color32::from_white_alpha(150);
    let font = egui::FontId::proportional(18.0);

    painter.circle_filled(point(base), STICK_RADIUS, shade);
    painter.circle_filled(point(knob), 26.0, light);
    painter.circle_filled(point(jump_center), JUMP_RADIUS, shade);
    painter.text(
        point(jump_center),
        egui::Align2::CENTER_CENTER,
        "Lompat",
        font.clone(),
        egui::Color32::WHITE,
    );
    let stop_rect = egui::Rect::from_min_max(point(stop_area.min), point(stop_area.max));
    painter.rect_filled(stop_rect, 8.0, shade);
    painter.text(
        stop_rect.center(),
        egui::Align2::CENTER_CENTER,
        "■ Stop",
        font,
        egui::Color32::WHITE,
    );
}
