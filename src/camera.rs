//! Kamera orbit dan semua gestur sentuh di viewport.
//!
//! 1 jari: putar kamera, atau ubah part terpilih kalau jarinya mulai di part itu.
//! 2 jari: cubit untuk zoom, geser untuk pan. Ketuk: pilih part.

use crate::geometry::snap;
use crate::scene::{hit_part, Part, Selection};
use bevy::prelude::*;
use std::collections::HashMap;

const TAP_SLOP: f32 = 12.0;

#[derive(Resource, Default, PartialEq, Clone, Copy)]
pub enum Tool {
    #[default]
    Move,
    Rotate,
    Scale,
}

/// Area layar yang tidak tertutup panel UI.
#[derive(Resource)]
pub struct ViewArea(pub Rect);

#[derive(Component)]
pub struct Orbit {
    target: Vec3,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Orbit {
    pub fn target(&self) -> Vec3 {
        self.target
    }

    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    pub fn transform(&self) -> Transform {
        let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, -self.pitch, 0.0);
        Transform::from_translation(self.target + rotation * Vec3::new(0.0, 0.0, self.distance))
            .looking_at(self.target, Vec3::Y)
    }
}

pub fn setup_camera(mut commands: Commands) {
    let orbit = Orbit {
        target: Vec3::new(0.0, 1.0, 0.0),
        yaw: 0.6,
        pitch: 0.55,
        distance: 14.0,
    };
    commands.spawn((Camera3d::default(), Msaa::Off, orbit.transform(), orbit));
}

/// Perubahan part yang sedang diseret.
struct Drag {
    entity: Entity,
    /// Selisih posisi part dengan titik sentuh pada bidang geser.
    offset: Vec3,
    start_rotation: f32,
    start_size: [f32; 3],
}

#[derive(Default)]
pub struct Gesture {
    /// Posisi terakhir tiap jari yang mulai di viewport.
    fingers: HashMap<u64, Vec2>,
    tap: Option<u64>,
    drag: Option<Drag>,
}

/// Titik potong ray dengan bidang horizontal setinggi `height`.
fn on_plane(ray: Ray3d, height: f32) -> Option<Vec3> {
    let direction = *ray.direction;
    if direction.y.abs() < 1e-4 {
        return None;
    }
    let t = (height - ray.origin.y) / direction.y;
    (t > 0.0 && t < 500.0).then(|| ray.origin + direction * t)
}

pub fn touch_controls(
    touches: Res<Touches>,
    area: Res<ViewArea>,
    tool: Res<Tool>,
    mut selection: ResMut<Selection>,
    mut gesture: Local<Gesture>,
    mut cameras: Query<(&Camera, &GlobalTransform, &mut Transform, &mut Orbit)>,
    mut parts: Query<(Entity, &mut Part)>,
) {
    let Ok((camera, camera_global, mut camera_transform, mut orbit)) = cameras.get_single_mut()
    else {
        return;
    };
    let ray_at = |pos: Vec2| camera.viewport_to_world(camera_global, pos).ok();

    for touch in touches.iter_just_pressed() {
        let start = touch.start_position();
        if !area.0.contains(start) {
            continue;
        }
        gesture.fingers.insert(touch.id(), start);
        if gesture.fingers.len() > 1 {
            gesture.tap = None;
            gesture.drag = None;
            continue;
        }
        gesture.tap = Some(touch.id());
        gesture.drag = selection.0.and_then(|entity| {
            let (_, part) = parts.get(entity).ok()?;
            let data = &part.0;
            if data.locked {
                return None;
            }
            let ray = ray_at(start)?;
            hit_part(data, ray)?;
            let position = Vec3::from_array(data.position);
            let offset = on_plane(ray, position.y).map_or(Vec3::ZERO, |p| position - p);
            Some(Drag {
                entity,
                offset,
                start_rotation: data.rotation[1],
                start_size: data.size,
            })
        });
    }

    // Jari yang diangkat (termasuk dibatalkan sistem).
    let lifted: Vec<u64> = gesture
        .fingers
        .keys()
        .copied()
        .filter(|id| touches.get_pressed(*id).is_none())
        .collect();
    for id in lifted {
        gesture.fingers.remove(&id);
        if gesture.tap != Some(id) {
            continue;
        }
        gesture.tap = None;
        let Some(ray) = touches.get_released(id).and_then(|t| ray_at(t.position())) else {
            continue;
        };
        // Pilih part terdekat yang tidak terkunci.
        selection.0 = parts
            .iter()
            .filter(|(_, part)| !part.0.locked)
            .filter_map(|(entity, part)| hit_part(&part.0, ray).map(|t| (entity, t)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(entity, _)| entity);
    }
    if gesture.fingers.is_empty() {
        gesture.drag = None;
        return;
    }

    // (id, posisi lama, posisi baru, posisi awal)
    let mut moves: Vec<(u64, Vec2, Vec2, Vec2)> = gesture
        .fingers
        .iter()
        .filter_map(|(id, old)| {
            let touch = touches.get_pressed(*id)?;
            Some((*id, *old, touch.position(), touch.start_position()))
        })
        .collect();
    moves.sort_by_key(|m| m.0);

    match moves[..] {
        [(id, old, new, start)] => {
            if gesture.tap == Some(id) {
                if new.distance(start) < TAP_SLOP {
                    return;
                }
                gesture.tap = None;
            }
            gesture.fingers.insert(id, new);
            if let Some(drag) = &gesture.drag {
                let Ok((_, mut part)) = parts.get_mut(drag.entity) else {
                    return;
                };
                let mut data = part.0.clone();
                match *tool {
                    Tool::Move => {
                        if let Some(p) = ray_at(new).and_then(|r| on_plane(r, data.position[1])) {
                            data.position[0] = snap(p.x + drag.offset.x, 0.25);
                            data.position[2] = snap(p.z + drag.offset.z, 0.25);
                        }
                    }
                    Tool::Rotate => {
                        let degrees = drag.start_rotation + (new.x - start.x) * 0.5;
                        data.rotation[1] = snap(degrees, 15.0) % 360.0;
                    }
                    Tool::Scale => {
                        // Geser ke kanan/atas memperbesar.
                        let delta = (new.x - start.x) - (new.y - start.y);
                        let factor = (delta * 0.005).exp();
                        data.size = drag
                            .start_size
                            .map(|s| snap(s * factor, 0.25).clamp(0.25, 100.0));
                    }
                }
                if data != part.0 {
                    part.0 = data;
                }
            } else {
                let delta = new - old;
                orbit.yaw -= delta.x * 0.006;
                orbit.pitch = (orbit.pitch + delta.y * 0.006).clamp(0.05, 1.5);
                *camera_transform = orbit.transform();
            }
        }
        [(a, a_old, a_new, _), (b, b_old, b_new, _), ..] => {
            gesture.fingers.insert(a, a_new);
            gesture.fingers.insert(b, b_new);
            let old_span = a_old.distance(b_old);
            let new_span = a_new.distance(b_new);
            if old_span > 1.0 && new_span > 1.0 {
                orbit.distance = (orbit.distance * old_span / new_span).clamp(3.0, 80.0);
            }
            let delta = (a_new + b_new - a_old - b_old) * 0.5;
            let scale = orbit.distance * 0.0016;
            let right = *camera_transform.right();
            let up = *camera_transform.up();
            orbit.target += (-right * delta.x + up * delta.y) * scale;
            *camera_transform = orbit.transform();
        }
        [] => {}
    }
}
