mod intro;
mod scene;
mod snow;
mod tree_scene;
mod view;
mod world;

use exact_gpu::Registry;

pub static REGISTRY: Registry = Registry {
    surfaces: &[("tree_scene", 1, || Box::new(tree_scene::TreeScene::new()))],
    shaders: &[],
};
exact_gpu::module!(REGISTRY);
