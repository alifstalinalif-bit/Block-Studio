//! Matematika murni (tanpa Bevy) untuk memilih part dengan ketukan.
//! Ray sudah diubah ke ruang lokal part, jadi tiap bentuk berukuran 1x1x1.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Solid {
    Block,
    Sphere,
    Cylinder,
}

/// Jarak `t` terdekat (>= 0) tempat ray mengenai bentuk, atau `None`.
pub fn ray_hit(solid: Solid, o: [f32; 3], d: [f32; 3]) -> Option<f32> {
    match solid {
        Solid::Block => hit_block(o, d),
        Solid::Sphere => hit_sphere(o, d),
        Solid::Cylinder => hit_cylinder(o, d),
    }
}

/// Bulatkan ke kelipatan `step`.
pub fn snap(value: f32, step: f32) -> f32 {
    (value / step).round() * step
}

fn hit_block(o: [f32; 3], d: [f32; 3]) -> Option<f32> {
    let mut near = f32::NEG_INFINITY;
    let mut far = f32::INFINITY;
    for i in 0..3 {
        if d[i].abs() < 1e-8 {
            if o[i].abs() > 0.5 {
                return None;
            }
            continue;
        }
        let a = (-0.5 - o[i]) / d[i];
        let b = (0.5 - o[i]) / d[i];
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    if near > far || far < 0.0 {
        return None;
    }
    Some(if near >= 0.0 { near } else { far })
}

/// Akar persamaan a*t^2 + b*t + c = 0, diurutkan dari yang kecil.
fn roots(a: f32, b: f32, c: f32) -> Option<[f32; 2]> {
    let disc = b * b - 4.0 * a * c;
    if a.abs() < 1e-8 || disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    Some([(-b - s) / (2.0 * a), (-b + s) / (2.0 * a)])
}

fn hit_sphere(o: [f32; 3], d: [f32; 3]) -> Option<f32> {
    let a = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let b = 2.0 * (o[0] * d[0] + o[1] * d[1] + o[2] * d[2]);
    let c = o[0] * o[0] + o[1] * o[1] + o[2] * o[2] - 0.25;
    roots(a, b, c)?.into_iter().find(|t| *t >= 0.0)
}

fn hit_cylinder(o: [f32; 3], d: [f32; 3]) -> Option<f32> {
    let mut best: Option<f32> = None;
    let mut consider = |t: f32| {
        if t >= 0.0 && best.map_or(true, |x| t < x) {
            best = Some(t);
        }
    };
    // Selimut
    let a = d[0] * d[0] + d[2] * d[2];
    let b = 2.0 * (o[0] * d[0] + o[2] * d[2]);
    let c = o[0] * o[0] + o[2] * o[2] - 0.25;
    if let Some(ts) = roots(a, b, c) {
        for t in ts {
            if (o[1] + d[1] * t).abs() <= 0.5 {
                consider(t);
            }
        }
    }
    // Tutup atas dan bawah
    if d[1].abs() > 1e-8 {
        for y in [-0.5, 0.5] {
            let t = (y - o[1]) / d[1];
            let x = o[0] + d[0] * t;
            let z = o[2] + d[2] * t;
            if x * x + z * z <= 0.25 {
                consider(t);
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Solid; 3] = [Solid::Block, Solid::Sphere, Solid::Cylinder];

    #[test]
    fn hits_from_front() {
        for s in ALL {
            let t = ray_hit(s, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0]).unwrap();
            assert!((t - 4.5).abs() < 1e-4, "{s:?} {t}");
        }
    }

    #[test]
    fn misses() {
        for s in ALL {
            assert_eq!(ray_hit(s, [2.0, 0.0, 5.0], [0.0, 0.0, -1.0]), None);
            assert_eq!(ray_hit(s, [0.0, 0.0, 5.0], [0.0, 0.0, 1.0]), None);
        }
    }

    #[test]
    fn corner_only_hits_block() {
        let o = [0.45, 5.0, 0.45];
        let d = [0.0, -1.0, 0.0];
        assert!(ray_hit(Solid::Block, o, d).is_some());
        assert!(ray_hit(Solid::Sphere, o, d).is_none());
        assert!(ray_hit(Solid::Cylinder, o, d).is_none());
    }

    #[test]
    fn snapping() {
        assert_eq!(snap(1.13, 0.25), 1.25);
        assert_eq!(snap(-22.0, 15.0), -15.0);
    }
}
