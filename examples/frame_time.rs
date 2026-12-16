//! How long a frame takes, for one big model and for a scene of many small
//! ones. Run it with `cargo run --release --example frame_time`.
use glam::{Mat4, Vec3, Vec4};
use rasterm::engine::render::primitives::{create_cube, create_goblin};
use rasterm::engine::render::{Camera, Material, Mesh, Renderer, Scene, Texture};
use rasterm::loader::load_obj;
use std::path::Path;
use std::time::Instant;

const FRAMES: u32 = 60;

fn painted(colour: [f32; 3]) -> Material {
    let mut texture = Texture::new(1, 1);
    texture.set(0, 0, Vec4::new(colour[0], colour[1], colour[2], 1.0));
    Material::textured(texture)
}

/// The middle of the sorted times, and the quickest, in milliseconds.
fn time(name: &str, scene: &mut Scene, width: usize, height: usize) {
    let mut renderer = Renderer::new();
    renderer.resize(width, height);
    let aspect = width as f32 / height as f32;
    let camera = Camera {
        projection: Mat4::perspective_rh(23.4f32.to_radians(), aspect, 0.1, 100.0),
        view: Mat4::look_at_rh(Vec3::new(0.0, 2.0, 9.0), Vec3::ZERO, Vec3::Y),
    };
    let mut times: Vec<f32> = (0..FRAMES)
        .map(|i| {
            scene.matrix = Mat4::from_rotation_y(i as f32 * 0.05);
            let began = Instant::now();
            renderer.clear([0.0; 4]);
            renderer.render(&camera, scene);
            began.elapsed().as_secs_f32() * 1000.0
        })
        .collect();
    times.sort_by(f32::total_cmp);
    println!(
        "{name:<8} {width}x{height}  middle {:6.2} ms  best {:6.2} ms",
        times[times.len() / 2],
        times[0]
    );
}

fn main() -> anyhow::Result<()> {
    let mut one = Scene::new();
    let mut monkey = Mesh::new(
        load_obj(Path::new("models/suzanne.obj"))?,
        painted([0.8, 0.5, 0.3]),
    );
    monkey.matrix = Mat4::from_scale(Vec3::splat(2.0));
    one.add_mesh(monkey);

    let mut many = Scene::new();
    for i in 0..200u32 {
        let shape = if i % 2 == 0 {
            create_cube()
        } else {
            create_goblin()
        };
        let mut mesh = Mesh::new(shape, painted([0.3, 0.6, (i % 10) as f32 / 10.0]));
        let place = Vec3::new(
            (i % 20) as f32 * 0.5 - 5.0,
            ((i * 7) % 11) as f32 * 0.3 - 1.5,
            (i / 20) as f32 * 0.6 - 3.0,
        );
        mesh.matrix = Mat4::from_translation(place) * Mat4::from_scale(Vec3::splat(0.25));
        many.add_mesh(mesh);
    }
    for (width, height) in [(456, 285), (1280, 720)] {
        time("monkey", &mut one, width, height);
        time("crowd", &mut many, width, height);
    }
    Ok(())
}
