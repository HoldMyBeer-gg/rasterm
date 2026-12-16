//! What ends up in the picture: nearer things in front, at the right size.
use glam::{Mat4, Vec3, Vec4};
use rasterm::engine::render::primitives::create_cube;
use rasterm::engine::render::{Camera, Material, Mesh, Renderer, Scene, Texture};

const RED: Vec4 = Vec4::new(1.0, 0.0, 0.0, 1.0);
const BLUE: Vec4 = Vec4::new(0.0, 0.0, 1.0, 1.0);

fn cube(colour: Vec4, at: Vec3, size: Vec3) -> Mesh {
    let mut texture = Texture::new(1, 1);
    texture.set(0, 0, colour);
    let mut mesh = Mesh::new(create_cube(), Material::textured(texture));
    mesh.matrix = Mat4::from_translation(at) * Mat4::from_scale(size);
    mesh
}

/// Seen from the origin, looking down -z, a quarter turn from top to bottom.
fn draw(meshes: Vec<Mesh>) -> Renderer {
    let mut scene = Scene::new();
    for mesh in meshes {
        assert!(scene.add_mesh(mesh));
    }
    let camera = Camera {
        projection: Mat4::perspective_rh(90f32.to_radians(), 1.0, 0.1, 100.0),
        view: Mat4::IDENTITY,
    };
    let mut renderer = Renderer::new();
    renderer.resize(100, 100);
    renderer.clear([0.0; 4]);
    renderer.render(&camera, &scene);
    renderer
}

#[test]
fn the_nearer_cube_hides_the_farther_one_in_either_order() {
    let near = || cube(RED, Vec3::new(0.0, 0.0, -3.0), Vec3::splat(0.5));
    let far = || cube(BLUE, Vec3::new(0.0, 0.0, -6.0), Vec3::splat(0.5));
    for meshes in [vec![near(), far()], vec![far(), near()]] {
        let c = draw(meshes).color_buffer.get(50, 50);
        assert!(c.x > 0.1 && c.z == 0.0, "{c:?}");
    }
}

#[test]
fn a_shape_is_drawn_at_the_size_the_camera_gives_it() {
    // At 4 away and a quarter turn of view, the picture is 8 across, so a
    // plate 2 across covers a quarter of it.
    let plate = cube(RED, Vec3::new(0.0, 0.0, -4.0), Vec3::new(1.0, 1.0, 0.001));
    let picture = draw(vec![plate]).color_buffer;
    let across = (0..100).filter(|x| picture.get(*x, 50).w > 0.0).count();
    let down = (0..100).filter(|y| picture.get(50, *y).w > 0.0).count();
    assert!((24..=26).contains(&across), "{across} across");
    assert!((24..=26).contains(&down), "{down} down");
}

#[test]
fn what_is_behind_the_camera_is_not_drawn() {
    let behind = cube(RED, Vec3::new(0.0, 0.0, 4.0), Vec3::splat(0.5));
    let picture = draw(vec![behind]).color_buffer;
    assert!((0..100).all(|x| picture.get(x, 50).w == 0.0));
}

#[test]
fn a_texture_covers_its_shape_however_far_away_it_is() {
    for far in [2.0, 8.0] {
        let mut texture = Texture::new(2, 1);
        texture.set(0, 0, RED);
        texture.set(1, 0, BLUE);
        let mut plate = Mesh::new(create_cube(), Material::textured(texture));
        plate.matrix = Mat4::from_translation(Vec3::new(0.0, 0.0, -far))
            * Mat4::from_scale(Vec3::new(far * 0.5, far * 0.5, 0.001));
        // It fills the middle half of the picture: 25 to 75.
        let picture = draw(vec![plate]).color_buffer;
        let (left, right) = (picture.get(27, 50), picture.get(72, 50));
        assert!(left.x > 5.0 * left.z, "{far} away, left {left:?}");
        assert!(right.z > 5.0 * right.x, "{far} away, right {right:?}");
    }
}

#[test]
fn the_depth_buffer_holds_the_distance() {
    let wall = cube(RED, Vec3::new(0.0, 0.0, -5.0), Vec3::new(1.0, 1.0, 0.001));
    let renderer = draw(vec![wall]);
    assert!((renderer.depth_buffer.get(50, 50) - 5.0).abs() < 0.01);
    assert_eq!(renderer.depth_buffer.get(2, 2), f32::INFINITY);
}

/// The picture is drawn in bands, which must not show.
#[test]
fn a_shape_has_no_seams_at_any_size() {
    for (width, height) in [(1, 1), (3, 200), (200, 3), (97, 131)] {
        let mut scene = Scene::new();
        scene.add_mesh(cube(
            RED,
            Vec3::new(0.0, 0.0, -2.0),
            Vec3::new(50.0, 50.0, 0.5),
        ));
        let camera = Camera {
            projection: Mat4::perspective_rh(90f32.to_radians(), 1.0, 0.1, 100.0),
            view: Mat4::IDENTITY,
        };
        let mut renderer = Renderer::new();
        renderer.resize(width, height);
        renderer.clear([0.0; 4]);
        renderer.render(&camera, &scene);
        for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
            assert_eq!(
                renderer.color_buffer.get(x, y).w,
                1.0,
                "{width}x{height} at {x},{y}"
            );
        }
    }
}

#[test]
fn odd_scenes_do_not_panic() {
    let mut renderer = Renderer::new();
    renderer.resize(0, 0);
    renderer.render(&Camera::new(), &Scene::new());
    for bad in [f32::NAN, f32::INFINITY, 0.0, 1e30] {
        draw(vec![
            cube(RED, Vec3::splat(bad), Vec3::ONE),
            cube(RED, Vec3::ZERO, Vec3::splat(bad)),
        ]);
    }
}
