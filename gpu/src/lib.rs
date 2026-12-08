mod tree_scene;

use exact_gpu::Registry;

pub static REGISTRY: Registry = Registry {
    surfaces: &[("tree_scene", 3, || Box::new(tree_scene::TreeScene::new()))],
    shaders: &[],
};
exact_gpu::module!(REGISTRY);
