use std::path::PathBuf;

const FOREST: &str = include_str!("../assets/wallpapers/winter-forest.svg");
const EVENING: &str = include_str!("../assets/wallpapers/winter-evening.svg");
const NIGHT: &str = include_str!("../assets/wallpapers/winter-night.svg");

fn render_tree(source: &str, width: u32, height: u32) -> resvg::tiny_skia::Pixmap {
    use resvg::usvg::TreeParsing;
    let options = resvg::usvg::Options::default();
    let usvg_tree = resvg::usvg::Tree::from_str(source, &options).unwrap();
    let tree = resvg::Tree::from_usvg(&usvg_tree);
    let svg_width = tree.size.width();
    let svg_height = tree.size.height();
    assert!(svg_width > 0.0 && svg_height > 0.0);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height).unwrap();
    let scale = resvg::tiny_skia::Transform::from_scale(
        width as f32 / svg_width,
        height as f32 / svg_height,
    );
    tree.render(scale, &mut pixmap.as_mut());
    pixmap
}

fn assert_winter_scene(pixmap: &resvg::tiny_skia::Pixmap, name: &str) {
    let data = pixmap.data();
    let total = pixmap.width() as usize * pixmap.height() as usize;
    let mut bright = 0usize;
    let mut dark = 0usize;
    for index in 0..total {
        let pixel = &data[index * 4..index * 4 + 4];
        assert_eq!(pixel[3], 255, "{name} must be fully opaque at pixel {index}");
        let luminance =
            (pixel[0] as u32 * 299 + pixel[1] as u32 * 587 + pixel[2] as u32 * 114) / 1000;
        if luminance > 160 {
            bright += 1;
        }
        if luminance < 40 {
            dark += 1;
        }
    }
    assert!(bright > 20, "{name} must contain bright snow or moon pixels");
    assert!(dark > 20, "{name} must contain dark night or silhouette pixels");
}

#[test]
fn winter_wallpapers_render_opaque() {
    for (name, source) in [("forest", FOREST), ("evening", EVENING), ("night", NIGHT)] {
        let pixmap = render_tree(source, 480, 270);
        assert_winter_scene(&pixmap, name);
    }
}

#[test]
fn wallpaper_renders_to_temp_file() {
    let pixmap = render_tree(FOREST, 320, 180);
    let path = PathBuf::from(std::env::temp_dir().join("astral-wallpaper-test.png"));
    pixmap.save_png(&path).unwrap();
    assert!(path.is_file());
    let _ = std::fs::remove_file(path);
}
