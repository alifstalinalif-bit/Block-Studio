//! Part di dunia 3D: spawn, sinkronisasi, aksi editor, dan simpan/muat.

use crate::geometry::ray_hit;
use crate::model::{PartData, Project, Shape};
use bevy::prelude::*;
use bevy::window::AppLifecycle;
use std::path::PathBuf;

const SAVE_FILE: &str = "project.json";
const AUTOSAVE_FILE: &str = "autosave.json";

#[derive(Component)]
pub struct Part(pub PartData);

#[derive(Resource, Default)]
pub struct Selection(pub Option<Entity>);

#[derive(Resource, Default)]
pub struct Status(pub String);

#[derive(Resource)]
pub struct NextId(u32);

#[derive(Resource)]
pub struct PartMeshes {
    block: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
}

impl PartMeshes {
    fn get(&self, shape: Shape) -> Handle<Mesh> {
        match shape {
            Shape::Block => self.block.clone(),
            Shape::Sphere => self.sphere.clone(),
            Shape::Cylinder => self.cylinder.clone(),
        }
    }
}

#[derive(Event, Clone, Copy)]
pub enum EditorAction {
    Add(Shape),
    Duplicate,
    Delete,
    New,
    Save,
    Load,
}

pub fn rotation_of(data: &PartData) -> Quat {
    let [x, y, z] = data.rotation.map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

pub fn transform_of(data: &PartData) -> Transform {
    Transform {
        translation: Vec3::from_array(data.position),
        rotation: rotation_of(data),
        scale: Vec3::from_array(data.size),
    }
}

/// Jarak ray ke part ini, kalau kena.
pub fn hit_part(data: &PartData, ray: Ray3d) -> Option<f32> {
    let inverse = rotation_of(data).inverse();
    let size = Vec3::from_array(data.size).max(Vec3::splat(0.001));
    let origin = inverse * (ray.origin - Vec3::from_array(data.position)) / size;
    let direction = inverse * *ray.direction / size;
    ray_hit(data.shape.solid(), origin.to_array(), direction.to_array())
}

fn data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(dir) = bevy::window::ANDROID_APP
            .get()
            .and_then(|app| app.internal_data_path())
        {
            return dir;
        }
    }
    PathBuf::from(".")
}

fn write_project(file: &str, parts: Vec<PartData>) -> Result<(), String> {
    let json = serde_json::to_string_pretty(&Project { parts }).map_err(|e| e.to_string())?;
    let path = data_dir().join(file);
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&temp, &path).map_err(|e| e.to_string())
}

fn read_project(file: &str) -> Result<Project, String> {
    let json = std::fs::read_to_string(data_dir().join(file)).map_err(|e| e.to_string())?;
    serde_json::from_str(&json).map_err(|e| e.to_string())
}

fn spawn_part(
    commands: &mut Commands,
    meshes: &PartMeshes,
    materials: &mut Assets<StandardMaterial>,
    data: PartData,
) -> Entity {
    let [r, g, b] = data.color;
    commands
        .spawn((
            Mesh3d(meshes.get(data.shape)),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb_u8(r, g, b),
                perceptual_roughness: 0.8,
                ..default()
            })),
            transform_of(&data),
            Part(data),
        ))
        .id()
}

pub fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let part_meshes = PartMeshes {
        block: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5).mesh().ico(3).unwrap()),
        cylinder: meshes.add(Cylinder::new(0.5, 1.0)),
    };

    let project = read_project(AUTOSAVE_FILE)
        .or_else(|_| read_project(SAVE_FILE))
        .unwrap_or_else(|_| Project::starter());
    let mut next_id = 1;
    for data in project.parts {
        next_id = next_id.max(data.id + 1);
        spawn_part(&mut commands, &part_meshes, &mut materials, data);
    }
    commands.insert_resource(part_meshes);
    commands.insert_resource(NextId(next_id));

    commands.spawn((
        DirectionalLight {
            illuminance: 8_000.0,
            ..default()
        },
        Transform::from_xyz(6.0, 12.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

#[allow(clippy::too_many_arguments)]
pub fn apply_actions(
    mut commands: Commands,
    mut actions: EventReader<EditorAction>,
    parts: Query<(Entity, &Part)>,
    meshes: Res<PartMeshes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut selection: ResMut<Selection>,
    mut next_id: ResMut<NextId>,
    mut status: ResMut<Status>,
) {
    for action in actions.read() {
        let selected = selection
            .0
            .and_then(|e| parts.get(e).ok())
            .map(|(entity, part)| (entity, part.0.clone()));
        match *action {
            EditorAction::Add(shape) => {
                let id = next_id.0;
                next_id.0 += 1;
                let data = PartData {
                    id,
                    name: format!("{}{id}", shape.label()),
                    shape,
                    position: [0.0, 1.0, 0.0],
                    rotation: [0.0; 3],
                    size: [2.0; 3],
                    color: [70, 140, 230],
                    locked: false,
                };
                selection.0 = Some(spawn_part(&mut commands, &meshes, &mut materials, data));
                status.0 = "Part ditambahkan".into();
            }
            EditorAction::Duplicate => {
                if let Some((_, mut data)) = selected {
                    data.id = next_id.0;
                    next_id.0 += 1;
                    data.name = format!("{}{}", data.shape.label(), data.id);
                    data.position[0] += data.size[0];
                    data.locked = false;
                    selection.0 = Some(spawn_part(&mut commands, &meshes, &mut materials, data));
                    status.0 = "Part diduplikat".into();
                }
            }
            EditorAction::Delete => {
                if let Some((entity, _)) = selected {
                    commands.entity(entity).despawn();
                    selection.0 = None;
                    status.0 = "Part dihapus".into();
                }
            }
            EditorAction::New | EditorAction::Load => {
                let project = if matches!(action, EditorAction::New) {
                    Ok(Project::starter())
                } else {
                    read_project(SAVE_FILE)
                };
                match project {
                    Ok(project) => {
                        for (entity, _) in &parts {
                            commands.entity(entity).despawn();
                        }
                        selection.0 = None;
                        next_id.0 = 1;
                        for data in project.parts {
                            next_id.0 = next_id.0.max(data.id + 1);
                            spawn_part(&mut commands, &meshes, &mut materials, data);
                        }
                        status.0 = "Project dibuka".into();
                    }
                    Err(e) => status.0 = format!("Gagal memuat: {e}"),
                }
            }
            EditorAction::Save => {
                let data = parts.iter().map(|(_, p)| p.0.clone()).collect();
                status.0 = match write_project(SAVE_FILE, data) {
                    Ok(()) => "Tersimpan".into(),
                    Err(e) => format!("Gagal simpan: {e}"),
                };
            }
        }
    }
}

/// Terapkan perubahan data part ke tampilan 3D.
pub fn sync_parts(
    mut parts: Query<(&Part, &mut Transform, &MeshMaterial3d<StandardMaterial>), Changed<Part>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (part, mut transform, material) in &mut parts {
        *transform = transform_of(&part.0);
        if let Some(material) = materials.get_mut(&material.0) {
            let [r, g, b] = part.0.color;
            material.base_color = Color::srgb_u8(r, g, b);
        }
    }
}

/// Simpan otomatis saat aplikasi ditinggalkan.
pub fn autosave(mut lifecycle: EventReader<AppLifecycle>, parts: Query<&Part>) {
    for event in lifecycle.read() {
        if matches!(event, AppLifecycle::WillSuspend) {
            let data = parts.iter().map(|p| p.0.clone()).collect();
            if let Err(e) = write_project(AUTOSAVE_FILE, data) {
                error!("autosave gagal: {e}");
            }
        }
    }
}

pub fn draw_guides(mut gizmos: Gizmos, selection: Res<Selection>, parts: Query<&Part>) {
    let grid = Color::srgba(1.0, 1.0, 1.0, 0.12);
    for i in -12..=12 {
        let v = i as f32;
        gizmos.line(Vec3::new(v, 0.01, -12.0), Vec3::new(v, 0.01, 12.0), grid);
        gizmos.line(Vec3::new(-12.0, 0.01, v), Vec3::new(12.0, 0.01, v), grid);
    }
    if let Some(part) = selection.0.and_then(|e| parts.get(e).ok()) {
        let mut outline = transform_of(&part.0);
        outline.scale += Vec3::splat(0.04);
        gizmos.cuboid(outline, Color::srgb(1.0, 0.85, 0.1));
    }
}
