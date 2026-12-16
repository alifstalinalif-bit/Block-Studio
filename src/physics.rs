//! Fisika karakter tanpa Bevy: kapsul (3 bola bertumpuk) melawan part.

use crate::geometry::Solid;

type V = [f32; 3];

pub const RADIUS: f32 = 0.5;
/// Tinggi pusat tiap bola dari telapak kaki.
const SPHERES: [f32; 3] = [0.5, 1.0, 1.5];
const GRAVITY: f32 = 30.0;
const JUMP_SPEED: f32 = 12.5;
const WALK_SPEED: f32 = 8.0;
const MAX_FALL: f32 = 40.0;
const SUBSTEP: f32 = 1.0 / 120.0;

#[derive(Clone, Copy)]
pub struct Collider {
    pub solid: Solid,
    pub center: V,
    /// Arah sumbu lokal X, Y, Z di dunia (panjang 1).
    pub axes: [V; 3],
    /// Setengah ukuran di tiap sumbu.
    pub half: V,
}

#[derive(Clone, Copy)]
pub struct Body {
    /// Posisi telapak kaki.
    pub position: V,
    pub velocity: V,
    pub grounded: bool,
}

impl Body {
    pub fn at(position: V) -> Self {
        Body {
            position,
            velocity: [0.0; 3],
            grounded: false,
        }
    }
}

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: V) -> f32 {
    dot(a, a).sqrt()
}

fn normalize(a: V) -> V {
    let l = length(a);
    if l < 1e-6 {
        [0.0, 1.0, 0.0]
    } else {
        a.map(|x| x / l)
    }
}

fn sign(x: f32) -> f32 {
    if x < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// Normal dan kedalaman untuk titik `p` di luar bentuk, dengan titik terdekat `q`.
fn outside(p: V, q: V) -> Option<(V, f32)> {
    let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    let distance = length(d);
    (distance < RADIUS).then(|| (normalize(d), RADIUS - distance))
}

fn block_contact(p: V, h: V) -> Option<(V, f32)> {
    let q = [0, 1, 2].map(|i| p[i].clamp(-h[i], h[i]));
    if q != p {
        return outside(p, q);
    }
    // Pusat bola ada di dalam: keluar lewat sisi terdekat.
    let mut axis = 0;
    for i in 1..3 {
        if h[i] - p[i].abs() < h[axis] - p[axis].abs() {
            axis = i;
        }
    }
    let mut n = [0.0; 3];
    n[axis] = sign(p[axis]);
    Some((n, h[axis] - p[axis].abs() + RADIUS))
}

/// Elipsoid didekati secara radial (tepat untuk bola bulat).
fn sphere_contact(p: V, h: V) -> Option<(V, f32)> {
    let k = length([p[0] / h[0], p[1] / h[1], p[2] / h[2]]);
    if k < 1e-6 {
        return Some(([0.0, 1.0, 0.0], h[1] + RADIUS));
    }
    let surface = p.map(|x| x / k);
    let gap = length(p) - length(surface);
    let normal = normalize([0, 1, 2].map(|i| surface[i] / (h[i] * h[i])));
    (gap < RADIUS).then(|| (normal, RADIUS - gap))
}

fn cylinder_contact(p: V, h: V) -> Option<(V, f32)> {
    let k = ((p[0] / h[0]).powi(2) + (p[2] / h[2]).powi(2)).sqrt();
    let shrink = if k > 1.0 { 1.0 / k } else { 1.0 };
    let q = [p[0] * shrink, p[1].clamp(-h[1], h[1]), p[2] * shrink];
    if q != p {
        return outside(p, q);
    }
    let top = h[1] - p[1].abs();
    let side = (1.0 - k) * h[0].min(h[2]);
    if top < side {
        Some(([0.0, sign(p[1]), 0.0], top + RADIUS))
    } else {
        let n = [p[0] / (h[0] * h[0]), 0.0, p[2] / (h[2] * h[2])];
        let n = if length(n) < 1e-6 {
            [1.0, 0.0, 0.0]
        } else {
            normalize(n)
        };
        Some((n, side + RADIUS))
    }
}

/// Sentuhan bola berpusat di `center` dengan collider: (normal dunia, kedalaman).
fn contact(c: &Collider, center: V) -> Option<(V, f32)> {
    let rel = [0, 1, 2].map(|i| center[i] - c.center[i]);
    let local = c.axes.map(|axis| dot(rel, axis));
    let (n, depth) = match c.solid {
        Solid::Block => block_contact(local, c.half),
        Solid::Sphere => sphere_contact(local, c.half),
        Solid::Cylinder => cylinder_contact(local, c.half),
    }?;
    let world = [0, 1, 2].map(|i| c.axes[0][i] * n[0] + c.axes[1][i] * n[1] + c.axes[2][i] * n[2]);
    Some((world, depth))
}

fn resolve(body: &mut Body, colliders: &[Collider]) {
    for _ in 0..2 {
        for collider in colliders {
            for height in SPHERES {
                let p = body.position;
                let center = [p[0], p[1] + height, p[2]];
                let Some((n, depth)) = contact(collider, center) else {
                    continue;
                };
                if n[1] > 0.6 {
                    // Lantai: dorong lurus ke atas supaya tidak merosot.
                    body.position[1] += depth / n[1];
                    body.grounded = true;
                    body.velocity[1] = body.velocity[1].max(0.0);
                } else {
                    for i in 0..3 {
                        body.position[i] += n[i] * depth;
                    }
                    if n[1] < -0.6 {
                        body.velocity[1] = body.velocity[1].min(0.0);
                    }
                }
            }
        }
    }
}

/// Majukan karakter selama `dt` detik. `walk` = arah dunia (x, z), panjang <= 1.
pub fn step(body: &mut Body, walk: [f32; 2], jump: bool, colliders: &[Collider], dt: f32) {
    let steps = (dt / SUBSTEP).ceil().max(1.0) as u32;
    let h = dt / steps as f32;
    for _ in 0..steps {
        body.velocity[0] = walk[0] * WALK_SPEED;
        body.velocity[2] = walk[1] * WALK_SPEED;
        if jump && body.grounded {
            body.velocity[1] = JUMP_SPEED;
        }
        body.velocity[1] = (body.velocity[1] - GRAVITY * h).max(-MAX_FALL);
        for i in 0..3 {
            body.position[i] += body.velocity[i] * h;
        }
        body.grounded = false;
        resolve(body, colliders);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AXES: [V; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn part(solid: Solid, center: V, half: V) -> Collider {
        Collider {
            solid,
            center,
            axes: AXES,
            half,
        }
    }

    fn floor() -> Collider {
        part(Solid::Block, [0.0, -0.5, 0.0], [12.0, 0.5, 12.0])
    }

    fn run(body: &mut Body, walk: [f32; 2], jump: bool, world: &[Collider], seconds: f32) {
        for _ in 0..(seconds * 60.0) as u32 {
            step(body, walk, jump, world, 1.0 / 60.0);
        }
    }

    #[test]
    fn lands_and_stays_still() {
        for solid in [Solid::Block, Solid::Sphere, Solid::Cylinder] {
            let world = [part(solid, [0.0, -2.0, 0.0], [2.0, 2.0, 2.0])];
            let mut body = Body::at([0.0, 4.0, 0.0]);
            run(&mut body, [0.0, 0.0], false, &world, 2.0);
            assert!(body.grounded);
            assert!(body.position[1].abs() < 0.02, "{:?}", body.position);
            assert!(body.position[0].abs() < 0.02 && body.position[2].abs() < 0.02);
        }
    }

    #[test]
    fn walks_on_floor() {
        let mut body = Body::at([0.0, 0.0, 0.0]);
        run(&mut body, [1.0, 0.0], false, &[floor()], 0.5);
        assert!(body.position[0] > 3.5 && body.position[1].abs() < 0.02);
    }

    #[test]
    fn wall_blocks() {
        let wall = part(Solid::Block, [3.0, 3.0, 0.0], [0.125, 3.0, 5.0]);
        let mut body = Body::at([0.0, 0.0, 0.0]);
        run(&mut body, [1.0, 0.0], false, &[floor(), wall], 3.0);
        assert!(body.position[0] < 2.4, "{:?}", body.position);
    }

    #[test]
    fn jumps_onto_block() {
        let block = part(Solid::Block, [4.0, 1.0, 0.0], [2.0, 1.0, 2.0]);
        let world = [floor(), block];
        let mut body = Body::at([0.0, 0.0, 0.0]);
        run(&mut body, [0.0, 0.0], false, &world, 0.2);
        run(&mut body, [1.0, 0.0], true, &world, 0.45);
        run(&mut body, [0.0, 0.0], false, &world, 2.0);
        assert!((body.position[1] - 2.0).abs() < 0.05, "{:?}", body.position);
    }

    #[test]
    fn ceiling_stops_jump() {
        let ceiling = part(Solid::Block, [0.0, 3.5, 0.0], [3.0, 0.5, 3.0]);
        let world = [floor(), ceiling];
        let mut body = Body::at([0.0, 0.0, 0.0]);
        let mut highest: f32 = 0.0;
        for _ in 0..90 {
            step(&mut body, [0.0, 0.0], true, &world, 1.0 / 60.0);
            highest = highest.max(body.position[1]);
        }
        assert!(highest < 1.05, "{highest}");
    }

    #[test]
    fn climbs_ramp() {
        // Ramp miring 25 derajat (naik ke arah +x).
        let (s, c) = 25f32.to_radians().sin_cos();
        let ramp = Collider {
            solid: Solid::Block,
            center: [6.0, 1.0, 0.0],
            axes: [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]],
            half: [6.0, 0.25, 3.0],
        };
        let mut body = Body::at([0.0, 0.0, 0.0]);
        run(&mut body, [1.0, 0.0], false, &[floor(), ramp], 1.0);
        assert!(body.position[1] > 1.5, "{:?}", body.position);
    }
}
