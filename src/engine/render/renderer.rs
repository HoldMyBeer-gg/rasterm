use super::material::ShaderType;
use super::shaders::{BasicUniform, TexturedUniform};
use super::{Camera, Geometry, Material, Mesh, Scene, Texture};
use crate::engine::raster::{Band, DepthBuffer, Placed, Raster, VertexProgram};
use glam::Mat4;

pub struct Renderer {
    pub depth_buffer: DepthBuffer,
    pub color_buffer: Texture,
    width: usize,
    height: usize,
}

impl Renderer {
    pub fn new() -> Self {
        let width = 8;
        let height = 8;
        Self {
            depth_buffer: DepthBuffer::new(width, height),
            color_buffer: Texture::new(width, height),
            width,
            height,
        }
    }

    pub fn resize(&mut self, width: usize, height: usize) {
        if self.width != width || self.height != height {
            self.width = width;
            self.height = height;
            self.depth_buffer.resize(width, height);
            self.color_buffer.resize(width, height);
        }
    }

    pub fn clear(&mut self, color: [f32; 4]) {
        self.color_buffer.clear(color);
        self.depth_buffer.clear();
    }

    pub fn render(&mut self, camera: &Camera, scene: &Scene) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        // Laid out triangles take up memory, so a huge scene goes in parts.
        let mut rest = &scene.meshes[..];
        while !rest.is_empty() {
            let mut triangles = 0;
            let fits = rest.iter().take_while(|mesh| {
                let before = triangles;
                triangles += mesh.geometry.triangle_count();
                before < TRIANGLES_AT_ONCE
            });
            let (now, later) = rest.split_at(fits.count().max(1));
            self.render_meshes(camera, now, &scene.matrix);
            rest = later;
        }
    }

    fn render_meshes(&mut self, camera: &Camera, meshes: &[Mesh], transform: &Mat4) {
        let (width, height) = (self.width, self.height);
        let lay_out = |mesh| Draw::new(camera, mesh, transform, width, height);

        #[cfg(feature = "parallel")]
        {
            use rayon::prelude::*;
            let draws: Vec<Draw> = meshes.par_iter().map(lay_out).collect();
            // More bands than threads, since some parts of a picture are
            // busier than others.
            let rows = height.div_ceil(rayon::current_num_threads() * 4);
            let color = self
                .color_buffer
                .data_mut()
                .par_chunks_mut(rows * width * 4);
            let depth = self.depth_buffer.data_mut().par_chunks_mut(rows * width);
            color
                .zip(depth)
                .enumerate()
                .for_each(|(i, (color, depth))| {
                    let mut band = Band {
                        first_row: i * rows,
                        width,
                        color,
                        depth,
                    };
                    draws.iter().for_each(|draw| draw.fill(&mut band));
                });
        }
        #[cfg(not(feature = "parallel"))]
        {
            let mut band = Band {
                first_row: 0,
                width,
                color: self.color_buffer.data_mut(),
                depth: self.depth_buffer.data_mut(),
            };
            for mesh in meshes {
                lay_out(mesh).fill(&mut band);
            }
        }
    }
}

/// About how many triangles are laid out at a time.
const TRIANGLES_AT_ONCE: usize = 100_000;

/// What a material needs to colour a pixel.
enum Paint {
    Basic(BasicUniform),
    Gold(BasicUniform),
    Textured(TexturedUniform),
}

/// One mesh, laid out on the screen.
struct Draw<'a> {
    material: &'a Material,
    paint: Paint,
    triangles: Vec<Placed>,
}

impl<'a> Draw<'a> {
    fn new(camera: &Camera, mesh: &'a Mesh, transform: &Mat4, width: usize, height: usize) -> Self {
        let (material, matrix) = (&mesh.material, *transform * mesh.matrix);
        let (projection, view) = (camera.projection, camera.view);
        let geometry = &mesh.geometry;
        let basic = || {
            let uniform = material.build_uniform(projection, view, matrix);
            let program = &material.vertex_program;
            let triangles = lay_out(program, &uniform, geometry, width, height);
            (uniform, triangles)
        };
        let (paint, triangles) = match material.shader_type {
            ShaderType::Basic => {
                let (uniform, triangles) = basic();
                (Paint::Basic(uniform), triangles)
            }
            ShaderType::Gold => {
                let (uniform, triangles) = basic();
                (Paint::Gold(uniform), triangles)
            }
            ShaderType::Textured => {
                let uniform = material.build_textured_uniform(projection, view, matrix);
                let program = &material.textured_vertex_program;
                let triangles = lay_out(program, &uniform, geometry, width, height);
                (Paint::Textured(uniform), triangles)
            }
        };
        Self {
            material,
            paint,
            triangles,
        }
    }

    fn fill(&self, band: &mut Band) {
        let material = self.material;
        for triangle in &self.triangles {
            match &self.paint {
                Paint::Basic(uniform) => {
                    Raster::fill(&material.fragment_program_basic, uniform, triangle, band);
                }
                Paint::Gold(uniform) => {
                    Raster::fill(&material.fragment_program_gold, uniform, triangle, band);
                }
                Paint::Textured(uniform) => {
                    Raster::fill(&material.textured_fragment_program, uniform, triangle, band);
                }
            }
        }
    }
}

/// Run every vertex through its shader once, then lay out the triangles.
fn lay_out<V: VertexProgram>(
    program: &V,
    uniform: &V::Uniform,
    geometry: &Geometry,
    width: usize,
    height: usize,
) -> Vec<Placed> {
    let run = |vertex| Raster::run_vertex(program, uniform, vertex);
    let vertices: Vec<_> = geometry.vertices.iter().map(run).collect();
    let mut placed = Vec::with_capacity(geometry.triangle_count());
    for corners in geometry.indices.as_chunks::<3>().0 {
        let corners = corners.map(|i| &vertices[i]);
        Raster::place(corners, width, height, &mut placed);
    }
    placed
}

impl Default for Renderer {
    fn default() -> Self {
        Self::new()
    }
}
