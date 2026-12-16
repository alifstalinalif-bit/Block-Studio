//! Data project yang disimpan ke file JSON.

use crate::geometry::Solid;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Shape {
    Block,
    Sphere,
    Cylinder,
}

impl Shape {
    pub fn label(self) -> &'static str {
        match self {
            Shape::Block => "Balok",
            Shape::Sphere => "Bola",
            Shape::Cylinder => "Silinder",
        }
    }

    pub fn solid(self) -> Solid {
        match self {
            Shape::Block => Solid::Block,
            Shape::Sphere => Solid::Sphere,
            Shape::Cylinder => Solid::Cylinder,
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct PartData {
    pub id: u32,
    pub name: String,
    pub shape: Shape,
    pub position: [f32; 3],
    /// Derajat, urutan X, Y, Z.
    pub rotation: [f32; 3],
    pub size: [f32; 3],
    pub color: [u8; 3],
    /// Part terkunci tidak bisa dipilih atau digeser dari viewport.
    #[serde(default)]
    pub locked: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Project {
    pub parts: Vec<PartData>,
}

impl Project {
    pub fn starter() -> Self {
        Project {
            parts: vec![
                PartData {
                    id: 1,
                    name: "Baseplate".into(),
                    shape: Shape::Block,
                    position: [0.0, -0.5, 0.0],
                    rotation: [0.0; 3],
                    size: [24.0, 1.0, 24.0],
                    color: [90, 100, 110],
                    locked: true,
                },
                PartData {
                    id: 2,
                    name: "Balok2".into(),
                    shape: Shape::Block,
                    position: [0.0, 1.0, 0.0],
                    rotation: [0.0; 3],
                    size: [2.0, 2.0, 2.0],
                    color: [230, 80, 60],
                    locked: false,
                },
            ],
        }
    }
}
