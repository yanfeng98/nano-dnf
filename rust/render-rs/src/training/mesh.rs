//! The training view shares the desktop pixmap with the 2D renderer.

mod texture;

use std::ops::{Add, Mul, Sub};
pub(super) use texture::{Texture, TexturedVertex};

#[derive(Clone, Copy, Default)]
pub(super) struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub(super) const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

impl Vec3 {
    fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    fn cross(self, rhs: Self) -> Self {
        v(
            self.y * rhs.z - self.z * rhs.y,
            self.z * rhs.x - self.x * rhs.z,
            self.x * rhs.y - self.y * rhs.x,
        )
    }

    fn normalized(self) -> Self {
        self * self.dot(self).sqrt().max(f32::EPSILON).recip()
    }
}

impl Add for Vec3 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self {
        v(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self {
        v(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;

    fn mul(self, rhs: f32) -> Self {
        v(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Material {
    rgb: [u8; 3],
    glow: f32,
    alpha: u8,
}

pub(super) const fn color(r: u8, g: u8, b: u8) -> Material {
    Material {
        rgb: [r, g, b],
        glow: 0.0,
        alpha: 255,
    }
}

pub(super) const fn light(r: u8, g: u8, b: u8) -> Material {
    Material {
        rgb: [r, g, b],
        glow: 0.85,
        alpha: 255,
    }
}

pub(super) fn trail_light(alpha: u8) -> Material {
    Material {
        rgb: [255, 226, 157],
        glow: 1.0,
        alpha,
    }
}

#[derive(Clone, Copy)]
pub(super) struct Triangle([Vec3; 3], Material);

#[derive(Default)]
pub(super) struct Mesh(Vec<Triangle>);

impl Mesh {
    pub fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3, material: Material) {
        self.0.push(Triangle([a, b, c], material));
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, material: Material) {
        self.triangle(a, b, c, material);
        self.triangle(a, c, d, material);
    }

    pub fn cuboid(&mut self, center: Vec3, size: Vec3, material: Material) {
        let p = center - size * 0.5;
        let q = center + size * 0.5;
        let a = v(p.x, p.y, p.z);
        let b = v(q.x, p.y, p.z);
        let c = v(q.x, p.y, q.z);
        let d = v(p.x, p.y, q.z);
        let e = v(p.x, q.y, p.z);
        let f = v(q.x, q.y, p.z);
        let g = v(q.x, q.y, q.z);
        let h = v(p.x, q.y, q.z);
        for [a, b, c, d] in [
            [a, b, c, d],
            [e, h, g, f],
            [a, e, f, b],
            [b, f, g, c],
            [c, g, h, d],
            [d, h, e, a],
        ] {
            self.quad(a, b, c, d, material);
        }
    }

    /// Stacks elliptical sections with separate radius in x and z. Varying the
    /// centers tapers or bends a piece without losing its three-dimensional profile.
    pub fn loft(&mut self, sections: &[(Vec3, f32, f32)], sides: usize, material: Material) {
        let point = |(center, radius_x, radius_z): (Vec3, f32, f32), index: usize| {
            let angle = (index as f32 + 0.5) * std::f32::consts::TAU / sides as f32;
            let (sin, cos) = angle.sin_cos();
            center + v(cos * radius_x, 0.0, sin * radius_z)
        };
        for pair in sections.windows(2) {
            for i in 0..sides {
                self.quad(
                    point(pair[0], i),
                    point(pair[1], i),
                    point(pair[1], i + 1),
                    point(pair[0], i + 1),
                    material,
                );
            }
        }
        for section in [sections[0], sections[sections.len() - 1]] {
            for i in 0..sides {
                self.triangle(
                    section.0,
                    point(section, i),
                    point(section, i + 1),
                    material,
                );
            }
        }
    }

    /// A rectangular detail extruded along its own axis, for strips and armor trims.
    pub fn beam(&mut self, start: Vec3, end: Vec3, width: f32, thickness: f32, material: Material) {
        let axis = (end - start).normalized();
        let helper = if axis.y.abs() > 0.9 {
            v(0.0, 0.0, 1.0)
        } else {
            v(0.0, 1.0, 0.0)
        };
        let side = axis.cross(helper).normalized() * (width / 2.0);
        let face = side.cross(axis).normalized() * (thickness / 2.0);
        let ends = |p| {
            [
                p + side + face,
                p - side + face,
                p - side - face,
                p + side - face,
            ]
        };
        let [a, b, c, d] = ends(start);
        let [e, f, g, h] = ends(end);
        for [a, b, c, d] in [
            [a, b, c, d],
            [e, h, g, f],
            [a, e, f, b],
            [b, f, g, c],
            [c, g, h, d],
            [d, h, e, a],
        ] {
            self.quad(a, b, c, d, material);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    position: Vec3,
    sin: f32,
    cos: f32,
}

impl Pose {
    pub fn at(position: Vec3, yaw: f32) -> Self {
        let (sin, cos) = yaw.sin_cos();
        Self { position, sin, cos }
    }

    fn world(self, point: Vec3) -> Vec3 {
        self.position + self.direction(point)
    }

    fn direction(self, point: Vec3) -> Vec3 {
        v(
            point.x * self.cos + point.z * self.sin,
            point.y,
            point.z * self.cos - point.x * self.sin,
        )
    }
}

pub(super) struct View {
    eye: Vec3,
    forward: Vec3,
    right: Vec3,
    up: Vec3,
    orthographic_scale: Option<f32>,
}

impl View {
    pub fn orbit(target: Vec3, yaw: f32, pitch: f32, distance: f32) -> Self {
        let (sin_yaw, cos_yaw) = yaw.sin_cos();
        let (sin_pitch, cos_pitch) = pitch.sin_cos();
        let forward = v(sin_yaw * cos_pitch, -sin_pitch, cos_yaw * cos_pitch);
        let right = v(cos_yaw, 0.0, -sin_yaw);
        let up = forward.cross(right);
        Self {
            eye: target - forward * distance,
            forward,
            right,
            up,
            orthographic_scale: None,
        }
    }

    pub fn orthographic(target: Vec3, yaw: f32, pitch: f32, zoom_distance: f32) -> Self {
        // Use a fixed eye distance for clipping while zoom changes only scale.
        Self {
            orthographic_scale: Some(zoom_distance.recip()),
            ..Self::orbit(target, yaw, pitch, 9.5)
        }
    }

    pub fn distance(&self, point: Vec3) -> f32 {
        (point - self.eye).dot(self.forward)
    }

    fn local(&self, point: Vec3) -> Vec3 {
        let relative = point - self.eye;
        v(
            relative.dot(self.right),
            relative.dot(self.up),
            relative.dot(self.forward),
        )
    }
}

#[derive(Clone, Copy)]
struct Pixel {
    x: f32,
    y: f32,
    depth: f32,
}

const NEAR_PLANE: f32 = 0.16;
const FOG: [u8; 3] = [31, 48, 56];

pub(super) struct Rasterizer<'a> {
    pixels: &'a mut [u8],
    depth: &'a mut [f32],
    width: usize,
    height: usize,
    view: View,
}

impl<'a> Rasterizer<'a> {
    pub fn new(pixmap: &'a mut tiny_skia::Pixmap, depth: &'a mut [f32], view: View) -> Self {
        let width = pixmap.width() as usize;
        let height = pixmap.height() as usize;
        let pixels = pixmap.data_mut();
        depth.fill(f32::NEG_INFINITY);
        for (y, row) in pixels.chunks_exact_mut(width * 4).enumerate() {
            let t = y as f32 / height as f32;
            let rgba = [
                (13.0 + 23.0 * t) as u8,
                (24.0 + 31.0 * t) as u8,
                (34.0 + 31.0 * t) as u8,
                255,
            ];
            for pixel in row.chunks_exact_mut(4) {
                pixel.copy_from_slice(&rgba);
            }
        }
        Self {
            pixels,
            depth,
            width,
            height,
            view,
        }
    }

    pub fn distance(&self, point: Vec3) -> f32 {
        self.view.distance(point)
    }

    pub fn render(&mut self, mesh: &Mesh, pose: Pose) {
        for &Triangle(vertices, material) in &mesh.0 {
            self.render_triangle(vertices, material, pose);
        }
    }

    pub fn render_triangle(&mut self, local: [Vec3; 3], material: Material, pose: Pose) {
        let [a, b, c] = local.map(|point| pose.world(point));
        let mut normal = (b - a).cross(c - a).normalized();
        let toward_eye = if self.view.orthographic_scale.is_some() {
            self.view.forward * -1.0
        } else {
            self.view.eye - a
        };
        if normal.dot(toward_eye) < 0.0 {
            normal = normal * -1.0;
        }
        let forward = [a, b, c].map(|point| self.view.local(point));
        if forward.iter().all(|point| point.z < NEAR_PLANE) {
            return;
        }

        let distance = forward.iter().map(|point| point.z).sum::<f32>() / 3.0;
        let diffuse = normal.dot(v(-0.34, 0.81, -0.48)).max(0.0);
        let bounce = normal.dot(v(0.71, 0.35, 0.61)).max(0.0);
        let intensity = (0.48 + 0.55 * diffuse + 0.21 * bounce).max(material.glow);
        let fog = ((distance - 9.0) / 21.0).clamp(0.0, 0.78);
        let rgb = std::array::from_fn(|i| {
            let shade = (f32::from(material.rgb[i]) * intensity).min(255.0);
            (shade + (f32::from(FOG[i]) - shade) * fog) as u8
        });

        let mut clipped = [Vec3::default(); 4];
        let mut len = 0;
        let mut previous = forward[2];
        for point in forward {
            if (point.z >= NEAR_PLANE) != (previous.z >= NEAR_PLANE) {
                let t = (NEAR_PLANE - previous.z) / (point.z - previous.z);
                let mut intersection = previous + (point - previous) * t;
                intersection.z = NEAR_PLANE;
                clipped[len] = intersection;
                len += 1;
            }
            if point.z >= NEAR_PLANE {
                clipped[len] = point;
                len += 1;
            }
            previous = point;
        }

        let a = self.project(clipped[0]);
        for i in 2..len {
            let [r, g, b] = rgb;
            self.triangle(
                [a, self.project(clipped[i - 1]), self.project(clipped[i])],
                |_| [r, g, b, material.alpha],
            );
        }
    }

    fn project(&self, point: Vec3) -> Pixel {
        let (factor, depth) = if let Some(scale) = self.view.orthographic_scale {
            (scale, -point.z)
        } else {
            let inverse_z = point.z.recip();
            (inverse_z, inverse_z)
        };
        let scale = self.height as f32 * 0.94;
        Pixel {
            x: self.width as f32 * 0.5 + point.x * scale * factor,
            y: self.height as f32 * 0.52 - point.y * scale * factor,
            depth,
        }
    }

    fn triangle(&mut self, [a, b, c]: [Pixel; 3], shade: impl Fn([f32; 3]) -> [u8; 4]) {
        let signed_area = edge(a, b, c.x, c.y);
        let area = signed_area.abs();
        if area < 0.001 {
            return;
        }
        let winding = signed_area.signum();
        let x0 = a.x.min(b.x).min(c.x).floor().max(0.0) as usize;
        let y0 = a.y.min(b.y).min(c.y).floor().max(0.0) as usize;
        let x1 = (a.x.max(b.x).max(c.x).ceil() as usize).min(self.width);
        let y1 = (a.y.max(b.y).max(c.y).ceil() as usize).min(self.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let pairs = [(b, c), (c, a), (a, b)];
        let dx = pairs.map(|(from, to)| (from.y - to.y) * winding);
        let dy = pairs.map(|(from, to)| (to.x - from.x) * winding);
        let inverse_area = area.recip();
        let depth_weights = [a, b, c].map(|point| point.depth * inverse_area);
        let orthographic = self.view.orthographic_scale.is_some();
        let shade_weights = if orthographic {
            [inverse_area; 3]
        } else {
            depth_weights
        };
        let depth_step = dot(dx, depth_weights);
        let slopes = dx.map(f32::recip);
        let mut row =
            pairs.map(|(from, to)| edge(from, to, x0 as f32 + 0.5, y0 as f32 + 0.5) * winding);
        for y in y0..y1 {
            // The triangle's three half-planes bound one horizontal span.
            let mut first = 0;
            let mut last = (x1 - x0) as i32 - 1;
            for i in 0..3 {
                let boundary = -(row[i] + 0.001) * slopes[i];
                if dx[i] > 0.0 {
                    first = first.max(boundary.ceil() as i32);
                } else if dx[i] < 0.0 {
                    last = last.min(boundary.floor() as i32);
                } else if row[i] < -0.001 {
                    last = -1;
                }
            }
            if first <= last {
                let stride = y * self.width + x0;
                let mut depth = dot(row, depth_weights) + depth_step * first as f32;
                for index in stride + first as usize..=stride + last as usize {
                    if depth > self.depth[index] {
                        let column = (index - stride) as f32;
                        let normalization = if orthographic { 1.0 } else { depth.recip() };
                        let weighted = std::array::from_fn(|i| {
                            (row[i] + dx[i] * column) * shade_weights[i] * normalization
                        });
                        let rgba = shade(weighted);
                        let pixel = &mut self.pixels[4 * index..4 * index + 4];
                        if rgba[3] == 255 {
                            self.depth[index] = depth;
                            pixel.copy_from_slice(&rgba);
                        } else {
                            let alpha = u16::from(rgba[3]);
                            for i in 0..3 {
                                pixel[i] = ((u16::from(rgba[i]) * alpha
                                    + u16::from(pixel[i]) * (255 - alpha))
                                    / 255) as u8;
                            }
                        }
                    }
                    depth += depth_step;
                }
            }
            for i in 0..3 {
                row[i] += dy[i];
            }
        }
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn edge(from: Pixel, to: Pixel, x: f32, y: f32) -> f32 {
    (to.x - from.x) * (y - from.y) - (to.y - from.y) * (x - from.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orthographic_projection_keeps_actors_the_same_size_at_different_depths() {
        let mut pixmap = tiny_skia::Pixmap::new(100, 100).unwrap();
        let mut depth = vec![0.0; 100 * 100];
        let view = View::orthographic(v(0.0, 0.0, 0.0), 0.0, 0.3, 6.4);
        let raster = Rasterizer::new(&mut pixmap, &mut depth, view);
        let near = raster.project(v(1.0, 0.5, 2.0));
        let far = raster.project(v(1.0, 0.5, 8.0));
        assert_eq!((near.x, near.y), (far.x, far.y));
        assert!(near.depth > far.depth);

        let west = raster.project(raster.view.local(v(-1.0, 0.0, 0.0)));
        let east = raster.project(raster.view.local(v(1.0, 0.0, 0.0)));
        assert!(east.x > west.x);
        assert_eq!(east.y, west.y);
    }
}
