use super::{edge, v, Pixel, Pose, Rasterizer, Vec3, FOG, NEAR_PLANE};
use image::{imageops, ImageFormat, RgbImage};

pub(in crate::training) struct Texture(Vec<RgbImage>);

impl Texture {
    pub fn decode(jpeg: &[u8]) -> Option<Self> {
        let base = image::load_from_memory_with_format(jpeg, ImageFormat::Jpeg)
            .ok()?
            .into_rgb8();
        let mut levels = vec![base];
        while let Some(previous) = levels
            .last()
            .filter(|image| image.width().max(image.height()) > 8)
        {
            levels.push(imageops::resize(
                previous,
                (previous.width() / 2).max(1),
                (previous.height() / 2).max(1),
                imageops::FilterType::Triangle,
            ));
        }
        Some(Self(levels))
    }

    fn level(&self, [a, b, c]: [Pixel; 3], attrs: [Vec3; 3]) -> &RgbImage {
        let area = edge(a, b, c.x, c.y).abs().max(0.001);
        let derivative = |u: f32, w: f32| {
            let x = u * (c.y - a.y) - w * (b.y - a.y);
            let y = w * (b.x - a.x) - u * (c.x - a.x);
            x.abs().max(y.abs()) / area
        };
        let [a, b, c] = attrs;
        let u_step = derivative(b.x - a.x, c.x - a.x) * self.0[0].width() as f32;
        let v_step = derivative(b.y - a.y, c.y - a.y) * self.0[0].height() as f32;
        let level = u_step.max(v_step).max(1.0).log2() as usize;
        &self.0[level.min(self.0.len() - 1)]
    }
}

fn bilinear(texture: &RgbImage, u: f32, v: f32) -> [f32; 3] {
    let x = u.clamp(0.0, 1.0) * (texture.width() - 1) as f32;
    let y = v.clamp(0.0, 1.0) * (texture.height() - 1) as f32;
    let (x0, y0) = (x as u32, y as u32);
    let x1 = (x0 + 1).min(texture.width() - 1);
    let y1 = (y0 + 1).min(texture.height() - 1);
    let weights = [
        (1.0 - x.fract()) * (1.0 - y.fract()),
        x.fract() * (1.0 - y.fract()),
        (1.0 - x.fract()) * y.fract(),
        x.fract() * y.fract(),
    ];
    let pixels = [
        texture.get_pixel(x0, y0),
        texture.get_pixel(x1, y0),
        texture.get_pixel(x0, y1),
        texture.get_pixel(x1, y1),
    ];
    std::array::from_fn(|channel| {
        (0..4)
            .map(|i| weights[i] * f32::from(pixels[i][channel]))
            .sum()
    })
}

#[derive(Clone, Copy)]
pub(in crate::training) struct TexturedVertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: [f32; 2],
}

#[derive(Clone, Copy, Default)]
struct SurfacePoint {
    position: Vec3,
    // U, V and vertex illumination share the same perspective interpolation.
    attrs: Vec3,
}

impl Rasterizer<'_> {
    pub(in crate::training) fn render_textured(
        &mut self,
        vertices: [TexturedVertex; 3],
        pose: Pose,
        texture: &Texture,
        flash: bool,
    ) {
        let points = vertices.map(|vertex| {
            let normal = pose.direction(vertex.normal);
            let key = normal.dot(v(0.32, 0.82, -0.47)).max(0.0);
            let fill = normal.dot(v(-0.71, 0.32, 0.61)).max(0.0);
            SurfacePoint {
                position: self.view.local(pose.world(vertex.position)),
                attrs: v(vertex.uv[0], vertex.uv[1], 0.65 + 0.36 * key + 0.14 * fill),
            }
        });

        let mut clipped = [SurfacePoint::default(); 4];
        let mut count = 0;
        let mut previous = points[2];
        for point in points {
            let inside = point.position.z >= NEAR_PLANE;
            if inside != (previous.position.z >= NEAR_PLANE) {
                let t =
                    (NEAR_PLANE - previous.position.z) / (point.position.z - previous.position.z);
                let mut position = previous.position + (point.position - previous.position) * t;
                position.z = NEAR_PLANE;
                clipped[count] = SurfacePoint {
                    position,
                    attrs: previous.attrs + (point.attrs - previous.attrs) * t,
                };
                count += 1;
            }
            if inside {
                clipped[count] = point;
                count += 1;
            }
            previous = point;
        }

        for i in 2..count {
            let triangle = [clipped[0], clipped[i - 1], clipped[i]];
            let pixels = triangle.map(|point| self.project(point.position));
            let attrs = triangle.map(|point| point.attrs);
            let level = texture.level(pixels, attrs);
            let distance = triangle.iter().map(|point| point.position.z).sum::<f32>() / 3.0;
            let fog = ((distance - 9.0) / 21.0).clamp(0.0, 0.78);
            self.triangle(pixels, |[a, b, c]| {
                let sample = attrs[0] * a + attrs[1] * b + attrs[2] * c;
                let rgb = bilinear(level, sample.x, sample.y);
                let rgb: [u8; 3] = std::array::from_fn(|channel| {
                    let mut lit = (rgb[channel] * sample.z).clamp(0.0, 255.0);
                    if flash {
                        lit = lit * 0.60 + [255.0, 222.0, 157.0][channel] * 0.40;
                    }
                    (lit + (f32::from(FOG[channel]) - lit) * fog) as u8
                });
                [rgb[0], rgb[1], rgb[2], 255]
            });
        }
    }
}
