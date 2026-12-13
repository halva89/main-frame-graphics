pub mod scene_settings;
pub mod static_objects;
pub mod animated_objects;
pub mod mesh_loader;
pub mod bind;
mod addons;

pub use scene_settings::{SceneSettings, RenderMode, AaType};
pub use static_objects::parse_static;
pub use animated_objects::parse_animated;
pub use bind::Bind;

use crate::render::mesh::Mesh;
use crate::animation::AnimatedMesh;
use crate::types::Color;
use crate::math::Vec3;
use crate::physics::PhysicsProps;
use crate::render::mesh::TextureMode;
use std::fs;
use std::path::Path;
use crate::scene_parser::mesh_loader::load_obj;

pub enum SceneObject {
    Static(Mesh, Vec3, Vec3, Vec3, Option<PhysicsProps>, f32),
    Animated(AnimatedMesh, f32),
}

pub fn load_scene(path: &str) -> (SceneSettings, Vec<SceneObject>) {
    println!("[Parser] Loading scene: {}", path);

    let content = fs::read_to_string(path)
        .unwrap_or_else(|_| panic!("Scene file not found: {}", path));

    parse_scene_text_with_context(&content, Path::new(path).parent().unwrap_or(Path::new(".")), false, Some(Path::new(path)))
}

pub fn parse_scene_text(content: &str) -> (SceneSettings, Vec<SceneObject>) {
    parse_scene_text_with_context(content, Path::new("."), false, None)
}

pub fn parse_scene_text_with_context(content: &str, base_dir: &Path, random_enabled: bool, source_path: Option<&Path>) -> (SceneSettings, Vec<SceneObject>) {
    let (prepared, random_enabled) = addons::prepare(content, base_dir, random_enabled, source_path)
        .unwrap_or_else(|error| panic!("MFF addon error: {error}"));
    parse_prepared_scene(&prepared, random_enabled)
}

fn parse_prepared_scene(content: &str, random_enabled: bool) -> (SceneSettings, Vec<SceneObject>) {
    let lines: Vec<&str> = content.lines().collect();
    println!("[Parser] Read {} lines", lines.len());

    let mut settings = SceneSettings::default();
    let mut objects = Vec::new();
    let mut binds = Vec::new();
    let mut i = 0;
    let mut pending_pos: Option<Vec3> = None;
    let mut pending_rot: Option<Vec3> = None;
    let mut pending_scale: Option<Vec3> = None;
    let mut pending_phys: Option<PhysicsProps> = None;
    let mut pending_temp: Option<f32> = None;

    while i < lines.len() {
        let line = lines[i].trim();
        println!("[Parser] Line {}: '{}'", i, line);

        if line.is_empty() || line.starts_with('#') {
            i += 1;
            continue;
        }

        if line == "bind" {
            if let Some(bind) = bind::parse_bind(&lines, &mut i) {
                binds.push(bind);
            }
            continue;
        }

        if line.starts_with("window") || line.starts_with("title") {
            settings = scene_settings::parse_settings(&lines, &mut i);
            continue;
        }

        if line.starts_with("animate") {
            if let Some(obj) = animated_objects::parse_animated(&lines, &mut i, pending_temp.take().unwrap_or(0.0)) {
                objects.push(obj);
            }
            continue;
        }

        if line.starts_with("position ") || line.starts_with("pos ") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let x = parts[1].parse().unwrap_or(0.0);
                let y = parts[2].parse().unwrap_or(0.0);
                let z = parts[3].parse().unwrap_or(0.0);
                pending_pos = Some(Vec3::new(x, y, z));
            }
            i += 1;
            continue;
        }

        if line.starts_with("rotation") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let x = parts[1].parse().unwrap_or(0.0);
                let y = parts[2].parse().unwrap_or(0.0);
                let z = parts[3].parse().unwrap_or(0.0);
                pending_rot = Some(Vec3::new(x, y, z));
            }
            i += 1;
            continue;
        }

        if line.starts_with("scale") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 4 {
                let x = parts[1].parse().unwrap_or(1.0);
                let y = parts[2].parse().unwrap_or(1.0);
                let z = parts[3].parse().unwrap_or(1.0);
                pending_scale = Some(Vec3::new(x, y, z));
            }
            i += 1;
            continue;
        }

        if line.starts_with("physics") {
            let mut p = PhysicsProps::new();
            let val = line.split(':').nth(1).unwrap_or("");
            for part in val.split(',') {
                let kv: Vec<&str> = part.trim().split('=').collect();
                if kv.len() != 2 { continue; }
                let v = kv[1].trim().trim_end_matches('g').trim();
                if let Ok(n) = v.parse::<f32>() {
                    match kv[0].trim() {
                        "m" | "mass" => p.mass = n,
                        "f" | "restitution" | "elasticity" => p.restitution = n,
                        "p" | "density" => p.density = n,
                        _ => {}
                    }
                }
            }
            pending_phys = Some(p);
            i += 1;
            continue;
        }

        if line.starts_with("temp") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                pending_temp = parts[1].parse().ok();
                println!("[Parser] Pending temp: {:?}", pending_temp);
            }
            i += 1;
            continue;
        }

        let pos = pending_pos.take().unwrap_or(Vec3::zero());
        let rot = pending_rot.take().unwrap_or(Vec3::zero());
        let scale = pending_scale.take().unwrap_or(Vec3::one());
        let phys = pending_phys.take();
        let temp = pending_temp.take().unwrap_or(0.0);
        let shape = line;

        if shape == "cube" {
            if i + 1 >= lines.len() { i += 1; continue; }
            let size = lines[i + 1].split_whitespace().next().unwrap_or("1.0").parse().unwrap_or(1.0);
            let mut mesh = Mesh::cube(size);
            i += 2;
            if let Some(color_line) = lines.get(i) {
                if is_color_line(color_line) {
                    mesh.color = parse_color(color_line);
                    i += 1;
                }
            }

            // Optional texture lines follow the cube
            if i < lines.len() {
                let tline = lines[i].trim();
                if tline.starts_with("texture") {
                    apply_texture_directive(&mut mesh, tline);
                    i += 1;
                }
            }
            objects.push(SceneObject::Static(mesh, pos, rot, scale, phys, temp));
            continue;
        }

        if shape == "sphere" {
            if i + 2 >= lines.len() { i += 1; continue; }
            let radius = lines[i + 1].split_whitespace().next().unwrap_or("0.5").parse().unwrap_or(0.5);
            let segments = lines[i + 2].split_whitespace().next().unwrap_or("16").parse().unwrap_or(16);
            let mut mesh = Mesh::sphere(radius, segments);
            i += 3;
            if let Some(color_line) = lines.get(i) {
                if is_color_line(color_line) {
                    mesh.color = parse_color(color_line);
                    i += 1;
                }
            }

            if i < lines.len() {
                let tline = lines[i].trim();
                if tline.starts_with("texture") {
                    apply_texture_directive(&mut mesh, tline);
                    i += 1;
                }
            }
            objects.push(SceneObject::Static(mesh, pos, rot, scale, phys, temp));
            continue;
        }

        if shape == "mesh" || shape.starts_with("mesh ") {
            let inline_path = shape.strip_prefix("mesh").unwrap_or("").trim().trim_matches('"');
            let path = if inline_path.is_empty() {
                i += 1;
                lines.get(i).map(|s| s.trim().trim_matches('"')).unwrap_or("")
            } else {
                inline_path
            };
            if let Some(loaded) = load_obj(path) {
                let mut mesh = loaded.mesh;
                if let Some(next) = lines.get(i + 1) {
                    let values: Vec<&str> = next.split_whitespace().collect();
                    if values.len() == 3 && values.iter().all(|v| v.parse::<f32>().is_ok()) {
                        mesh.color = parse_color(next);
                        i += 1;
                    }
                }
                objects.push(SceneObject::Static(mesh, pos, rot, scale, phys, temp));
            }
            i += 1;
            continue;
        }

        if let Some(obj) = parse_static(line, &lines, &mut i, pos, rot, scale, phys, temp) {
            objects.push(obj);
            continue;
        }

        i += 1;
    }

    settings.binds = binds;
    settings.random_enabled = random_enabled;
    println!("[Parser] Loaded {} objects, {} binds", objects.len(), settings.binds.len());
    (settings, objects)
}

fn parse_color(line: &str) -> Color {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() >= 3 {
        Color::new(
            parts[0].parse().unwrap_or(1.0),
            parts[1].parse().unwrap_or(1.0),
            parts[2].parse().unwrap_or(1.0),
        )
    } else {
        Color::white()
    }
}

fn is_color_line(line: &str) -> bool {
    let values: Vec<&str> = line.split_whitespace().collect();
    values.len() == 3 && values.iter().all(|value| value.parse::<f32>().is_ok())
}

fn apply_texture_directive(mesh: &mut Mesh, line: &str) {
    let rest = line.strip_prefix("texture").unwrap_or("").trim();
    let parts: Vec<&str> = rest.split_whitespace().collect();
    if !parts.is_empty() {
        mesh.texture = Some(parts[0].trim_matches('"').to_string());
        for p in &parts[1..] {
            match *p {
                "expand" => mesh.texture_mode = TextureMode::Expand,
                "fill" => mesh.texture_mode = TextureMode::Fill,
                _ => {}
            }
        }
        println!("[Parser] Mesh texture: {:?} mode={:?}", mesh.texture, mesh.texture_mode);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_body_is_deferred_and_following_scene_is_parsed() {
        let source = "window 640 480\nbind\nkey F2\nwireframe toggle\nposition 2 0 0\ncube\n1\n1 0 0\n.bind\nsphere\n0.5\n8\n0 1 0\n";
        let (settings, objects) = parse_scene_text(source);
        assert_eq!((settings.width, settings.height), (640, 480));
        assert_eq!(settings.binds.len(), 1);
        assert_eq!(settings.binds[0].key, winit::keyboard::KeyCode::F2);
        assert_eq!(objects.len(), 1);
        assert!(matches!(objects[0], SceneObject::Static(_, _, _, _, _, _)));
    }

    #[test]
    fn static_obj_and_temperature_survive_settings_parse() {
        let scene = std::env::temp_dir().join(format!("main_frame_parser_{}.mff", std::process::id()));
        let obj = format!("{}/assets/cube.obj", env!("CARGO_MANIFEST_DIR"));
        fs::write(&scene, format!("window 640 480\ntemp 42\nmesh \"{}\"\n0.1 0.2 0.3\n", obj)).unwrap();
        let (settings, objects) = load_scene(scene.to_str().unwrap());
        fs::remove_file(scene).unwrap();
        assert_eq!((settings.width, settings.height), (640, 480));
        assert_eq!(objects.len(), 1);
        let SceneObject::Static(mesh, _, _, _, _, temp) = &objects[0] else { panic!("expected static mesh") };
        assert!(!mesh.indices.is_empty());
        assert_eq!(*temp, 42.0);
        assert_eq!(mesh.color, Color::new(0.1, 0.2, 0.3));
    }

    #[test]
    fn thermal_demo_keeps_each_temperature() {
        let scene = format!("{}/assets/thermal.mff", env!("CARGO_MANIFEST_DIR"));
        let (settings, objects) = load_scene(&scene);
        assert!(settings.thermal);
        let temps: Vec<f32> = objects.iter().filter_map(|obj| match obj {
            SceneObject::Static(_, _, _, _, _, temp) => Some(*temp),
            _ => None,
        }).collect();
        assert_eq!(temps, vec![0.0, -30.0, 0.0, 40.0, 300.0, 800.0, 2000.0, 15.0, 60.0, 1200.0, 3500.0]);
    }

    #[test]
    fn main_scene_combines_render_physics_animation_and_binds() {
        let scene = format!("{}/assets/main.mff", env!("CARGO_MANIFEST_DIR"));
        let (settings, objects) = load_scene(&scene);
        assert!(objects.len() >= 20, "main scene has only {} objects", objects.len());
        assert_eq!(settings.binds.len(), 6);
        assert!(settings.random_enabled);
        assert!(settings.binds.iter().any(|bind| bind.key == winit::keyboard::KeyCode::Space));
        let spawn = settings.binds.iter().find(|bind| bind.key == winit::keyboard::KeyCode::Space).unwrap();
        assert!(spawn.body.contains("position randnum(-9, 9) 6 randnum(-7, 7)"));
        assert!(settings.binds.iter().any(|bind| bind.key == winit::keyboard::KeyCode::F6));
        assert!(objects.iter().any(|object| matches!(object, SceneObject::Animated(_, _))));
        assert!(objects.iter().any(|object| matches!(object, SceneObject::Static(mesh, _, _, _, _, _) if mesh.texture.is_some())));
        assert!(objects.iter().any(|object| matches!(object, SceneObject::Static(_, _, _, _, Some(_), _))));
        assert!(mesh_loader::load_obj(&format!("{}/assets/cube.obj", env!("CARGO_MANIFEST_DIR"))).is_some());
    }

    #[test]
    fn random_demo_imports_fragment_and_keeps_bind_deferred() {
        let scene = format!("{}/assets/random_demo.mff", env!("CARGO_MANIFEST_DIR"));
        let (settings, objects) = load_scene(&scene);
        assert!(settings.random_enabled);
        assert_eq!(objects.len(), 2);
        assert_eq!(settings.binds.len(), 1);
        assert!(settings.binds[0].body.contains("randnum("));
        let SceneObject::Static(_, position, _, _, _, _) = &objects[1] else { panic!("expected sphere") };
        assert!((-4.0..=4.0).contains(&position.x));
        assert!(position.z == -2.0 || position.z == 2.0);
    }
}
