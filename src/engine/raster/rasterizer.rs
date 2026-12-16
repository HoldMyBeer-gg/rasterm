use super::clip::{clip_triangle_near, ClipVertex};
use super::{DepthBuffer, FragmentProgram, Vertex, VertexProgram};
use crate::engine::render::Texture;
use glam::{Vec2, Vec4};
use std::ops::Range;

pub struct Raster;

/// A triangle laid out on the screen, ready to be filled in.
pub(crate) struct Placed {
    corners: [Vec2; 3],
    inv_area: f32,
    /// Each corner's numbers and one, all over w.
    varyings: [Vertex; 3],
    inv_w: [f32; 3],
    columns: Range<usize>,
    rows: Range<usize>,
}

/// Some whole rows of the picture, which one thread has to itself.
pub(crate) struct Band<'a> {
    pub first_row: usize,
    pub width: usize,
    /// RGBA, four to a pixel.
    pub color: &'a mut [f32],
    pub depth: &'a mut [f32],
}

impl Raster {
    /// Render a triangle using programmable vertex and fragment shaders.
    /// Performs near-plane clipping via Sutherland-Hodgman before rasterization.
    #[allow(clippy::too_many_arguments)]
    pub fn triangle<V, F>(
        vertex_program: &V,
        fragment_program: &F,
        depth: &mut DepthBuffer,
        target: &mut Texture,
        uniform: &V::Uniform,
        vertex_0: &Vertex,
        vertex_1: &Vertex,
        vertex_2: &Vertex,
    ) where
        V: VertexProgram,
        F: FragmentProgram<Uniform = V::Uniform>,
    {
        let (width, height) = (target.width(), target.height());
        assert_eq!(
            (width, height),
            (depth.width(), depth.height()),
            "the picture and its depth buffer are different sizes"
        );
        if width == 0 || height == 0 {
            return;
        }
        let corners = [vertex_0, vertex_1, vertex_2]
            .map(|vertex| Self::run_vertex(vertex_program, uniform, vertex));
        let mut placed = Vec::new();
        Self::place(
            [&corners[0], &corners[1], &corners[2]],
            width,
            height,
            &mut placed,
        );
        let mut band = Band {
            first_row: 0,
            width,
            color: target.data_mut(),
            depth: depth.data_mut(),
        };
        for triangle in &placed {
            Self::fill(fragment_program, uniform, triangle, &mut band);
        }
    }

    /// Run the vertex shader on one vertex.
    pub(crate) fn run_vertex<V: VertexProgram>(
        program: &V,
        uniform: &V::Uniform,
        vertex: &Vertex,
    ) -> ClipVertex {
        let mut out = ClipVertex {
            position: Vec4::ZERO,
            varying: Vertex::new(vertex.len()),
        };
        program.main(uniform, vertex, &mut out.varying, &mut out.position);
        out
    }

    /// Clip a triangle and lay out what is left of it, up to two triangles.
    pub(crate) fn place(
        corners: [&ClipVertex; 3],
        width: usize,
        height: usize,
        out: &mut Vec<Placed>,
    ) {
        let clipped = clip_triangle_near(corners[0], corners[1], corners[2]);
        for (a, b, c) in clipped.triangles() {
            let corners = [clipped.get(a), clipped.get(b), clipped.get(c)];
            out.extend(Self::place_clipped(corners, width, height));
        }
    }

    fn place_clipped(corners: [&ClipVertex; 3], width: usize, height: usize) -> Option<Placed> {
        let half_w = width as f32 * 0.5;
        let half_h = height as f32 * 0.5;
        let [p0, p1, p2] = corners.map(|v| {
            Vec2::new(
                (v.position.x / v.position.w) * half_w + half_w,
                (-v.position.y / v.position.w) * half_h + half_h,
            )
        });

        // Triangle area (2x, signed)
        let area = Self::edge(p0, p1, p2);
        // Written so that an area that is not a number is turned away too.
        if !area.is_finite() || area.abs() < 0.001 {
            return None;
        }

        // Bounding box, clamped to screen
        let min = p0.min(p1).min(p2).max(Vec2::ZERO);
        let max = p0.max(p1).max(p2).ceil();
        let columns = min.x as usize..(max.x as usize).min(width);
        let rows = min.y as usize..(max.y as usize).min(height);
        if columns.is_empty() || rows.is_empty() {
            return None;
        }
        Some(Placed {
            corners: [p0, p1, p2],
            inv_area: 1.0 / area,
            varyings: corners.map(|v| v.varying.correct(v.position.w)),
            inv_w: corners.map(|v| 1.0 / v.position.w),
            columns,
            rows,
        })
    }

    /// Fill in the part of a triangle that falls in this band, testing every
    /// pixel of its bounding box with edge functions.
    pub(crate) fn fill<F: FragmentProgram>(
        program: &F,
        uniform: &F::Uniform,
        triangle: &Placed,
        band: &mut Band,
    ) {
        let [p0, p1, p2] = triangle.corners;
        let [iz0, iz1, iz2] = triangle.inv_w;
        let [vary0, vary1, vary2] = &triangle.varyings;
        let inv_area = triangle.inv_area;
        let columns = triangle.columns.clone();

        let band_rows = band.depth.len() / band.width;
        let first = triangle.rows.start.max(band.first_row);
        let last = triangle.rows.end.min(band.first_row + band_rows);
        for y in first..last {
            let start = (y - band.first_row) * band.width;
            let depths = &mut band.depth[start..start + band.width][columns.clone()];
            let colors = &mut band.color[start * 4..(start + band.width) * 4]
                [columns.start * 4..columns.end * 4];
            let fy = y as f32 + 0.5; // pixel center

            // The part of each edge function that is the same along the row.
            let row0 = (fy - p1.y) * (p2.x - p1.x);
            let row1 = (fy - p2.y) * (p0.x - p2.x);
            let row2 = (fy - p0.y) * (p1.x - p0.x);
            let pixels = depths.iter_mut().zip(colors.as_chunks_mut::<4>().0);
            for (x, (depth, color)) in columns.clone().zip(pixels) {
                let fx = x as f32 + 0.5; // pixel center

                // Barycentric weights via edge functions
                let w0 = ((fx - p1.x) * (p2.y - p1.y) - row0) * inv_area;
                let w1 = ((fx - p2.x) * (p0.y - p2.y) - row1) * inv_area;
                let w2 = ((fx - p0.x) * (p1.y - p0.y) - row2) * inv_area;

                // Inside test: pixel center must be inside triangle
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }

                // Only 1/w runs evenly across the screen, so that is what
                // gets interpolated. The depth is the distance itself.
                let frag_depth = 1.0 / (w0 * iz0 + w1 * iz1 + w2 * iz2);
                if frag_depth <= *depth {
                    *depth = frag_depth;
                    let varying = Vertex::interpolate(vary0, vary1, vary2, w0, w1, w2, frag_depth);
                    let mut shaded = Vec4::ZERO;
                    program.main(uniform, &varying, &mut shaded);
                    *color = shaded.to_array();
                }
            }
        }
    }

    /// Edge function: positive if point is on the left side of edge v0→v1
    #[inline(always)]
    fn edge(v0: Vec2, v1: Vec2, p: Vec2) -> f32 {
        (p.x - v0.x) * (v1.y - v0.y) - (p.y - v0.y) * (v1.x - v0.x)
    }
}
