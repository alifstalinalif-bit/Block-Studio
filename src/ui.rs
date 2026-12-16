//! Toolbar, panel Explorer, dan panel Properties.

use crate::camera::{Tool, ViewArea};
use crate::model::Shape;
use crate::play::Mode;
use crate::scene::{EditorAction, Part, Selection, Status};
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};

const PALETTE: [[u8; 3]; 8] = [
    [230, 80, 60],
    [240, 160, 40],
    [240, 220, 60],
    [80, 180, 90],
    [70, 140, 230],
    [150, 90, 200],
    [240, 240, 240],
    [50, 50, 55],
];

pub struct Panels {
    explorer: bool,
    properties: bool,
}

impl Default for Panels {
    fn default() -> Self {
        Panels {
            explorer: true,
            properties: true,
        }
    }
}

fn vector_row(
    ui: &mut egui::Ui,
    title: &str,
    values: &mut [f32; 3],
    speed: f32,
    range: std::ops::RangeInclusive<f32>,
) {
    ui.label(title);
    ui.horizontal(|ui| {
        for (value, axis) in values.iter_mut().zip(["X ", "Y ", "Z "]) {
            ui.add(
                egui::DragValue::new(value)
                    .prefix(axis)
                    .speed(speed)
                    .range(range.clone())
                    .max_decimals(2),
            );
        }
    });
}

#[allow(clippy::too_many_arguments)]
pub fn editor_ui(
    mut contexts: EguiContexts,
    mut parts: Query<(Entity, &mut Part)>,
    mut selection: ResMut<Selection>,
    mut tool: ResMut<Tool>,
    mut actions: EventWriter<EditorAction>,
    mut area: ResMut<ViewArea>,
    status: Res<Status>,
    mut mode: ResMut<Mode>,
    mut panels: Local<Panels>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else {
        return;
    };
    ctx.style_mut(|style| {
        style.spacing.button_padding = egui::vec2(8.0, 6.0);
        style.spacing.interact_size.y = 30.0;
    });

    egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
        egui::ScrollArea::horizontal().show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("▶ Play").clicked() {
                    *mode = Mode::Play;
                }
                ui.separator();
                ui.toggle_value(&mut panels.explorer, "Explorer");
                ui.separator();
                for shape in [Shape::Block, Shape::Sphere, Shape::Cylinder] {
                    if ui.button(format!("+ {}", shape.label())).clicked() {
                        actions.send(EditorAction::Add(shape));
                    }
                }
                ui.separator();
                ui.selectable_value(&mut *tool, Tool::Move, "Geser");
                ui.selectable_value(&mut *tool, Tool::Rotate, "Putar");
                ui.selectable_value(&mut *tool, Tool::Scale, "Ukuran");
                ui.separator();
                for (text, action) in [
                    ("Duplikat", EditorAction::Duplicate),
                    ("Hapus", EditorAction::Delete),
                    ("Simpan", EditorAction::Save),
                    ("Muat", EditorAction::Load),
                ] {
                    if ui.button(text).clicked() {
                        actions.send(action);
                    }
                }
                ui.menu_button("Baru", |ui| {
                    if ui.button("Ya, kosongkan project").clicked() {
                        actions.send(EditorAction::New);
                        ui.close_menu();
                    }
                });
                ui.separator();
                ui.toggle_value(&mut panels.properties, "Properties");
                ui.label(&status.0);
            });
        });
    });

    if panels.explorer {
        egui::SidePanel::left("explorer")
            .resizable(false)
            .exact_width(140.0)
            .show(ctx, |ui| {
                ui.heading("Explorer");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut list: Vec<_> = parts
                        .iter()
                        .map(|(e, p)| (p.0.id, e, p.0.name.clone()))
                        .collect();
                    list.sort_by_key(|item| item.0);
                    for (_, entity, name) in list {
                        let selected = selection.0 == Some(entity);
                        if ui.selectable_label(selected, name).clicked() {
                            selection.0 = Some(entity);
                        }
                    }
                });
            });
    }

    if panels.properties {
        egui::SidePanel::right("properties")
            .resizable(false)
            .exact_width(210.0)
            .show(ctx, |ui| {
                ui.heading("Properties");
                let Some(entity) = selection.0 else {
                    ui.label("Ketuk sebuah part untuk memilih.");
                    return;
                };
                let Ok((_, mut part)) = parts.get_mut(entity) else {
                    return;
                };
                let mut data = part.0.clone();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.strong(&data.name);
                    ui.label(data.shape.label());
                    ui.checkbox(&mut data.locked, "Kunci");
                    vector_row(ui, "Posisi", &mut data.position, 0.05, -500.0..=500.0);
                    vector_row(ui, "Rotasi", &mut data.rotation, 1.0, -360.0..=360.0);
                    vector_row(ui, "Ukuran", &mut data.size, 0.05, 0.25..=100.0);
                    ui.label("Warna");
                    ui.horizontal_wrapped(|ui| {
                        for color in PALETTE {
                            let [r, g, b] = color;
                            let swatch = egui::Button::new("")
                                .fill(egui::Color32::from_rgb(r, g, b))
                                .min_size(egui::vec2(36.0, 30.0));
                            if ui.add(swatch).clicked() {
                                data.color = color;
                            }
                        }
                    });
                });
                if data != part.0 {
                    part.0 = data;
                }
            });
    }

    let free = ctx.available_rect();
    area.0 = if ctx.memory(|memory| memory.any_popup_open()) {
        Rect::new(-1.0, -1.0, -1.0, -1.0)
    } else {
        Rect::new(free.min.x, free.min.y, free.max.x, free.max.y)
    };
}
