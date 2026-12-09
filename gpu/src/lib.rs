mod draw;
mod gesture;
mod home;
mod home_scene;
mod intro;
mod lights;
mod scene;
mod snow;
mod terrain;
mod tree_scene;
mod view;
mod world;

use exact_gpu::Registry;

pub static REGISTRY: Registry = Registry {
    surfaces: &[
        ("tree_scene", 5, || Box::new(tree_scene::TreeScene::new())),
        ("home_scene", 3, || Box::new(home_scene::HomeScene::new())),
    ],
    shaders: &[],
};
exact_gpu::module!(REGISTRY);
