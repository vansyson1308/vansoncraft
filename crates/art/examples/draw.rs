//! Draw a scene file to a PNG: `cargo run -p vansoncraft-art --example draw -- scene.json out.png [scale]`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "a development tool")]

use std::sync::Arc;

use vansoncraft_doc::{Document, Node, NodeKind};
use vansoncraft_geom::Rect;
use vansoncraft_render::encode::{RasterExportOptions, RasterFormat};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    let t = std::time::Instant::now();
    let mut scene = match vansoncraft_art::scene::Scene::new(&v) {
        Ok(s) => s,
        Err(e) => panic!("{e}"),
    };
    scene.choose();
    let d = vansoncraft_art::compile::compile(&scene, None).unwrap();
    let took = t.elapsed();
    let mut doc = Document::new(scene.width, scene.height);
    let layer = doc.default_layer().unwrap();
    let mut n = 0;
    for u in &d.units {
        let kids = u
            .pieces
            .iter()
            .map(|p| {
                n += 1;
                let mut node = Node::path(doc.alloc_id(), p.path.clone(), vansoncraft_art::node::appearance(p));
                node.name = Some(p.name.clone());
                node.opacity = p.opacity as f32;
                node.blend = p.blend;
                Arc::new(node)
            })
            .collect();
        let id = doc.alloc_id();
        let g = Node::new(id, NodeKind::Group { children: kids, clip: false });
        let at = doc.node(layer).unwrap().children().unwrap().len();
        doc.insert(Some(layer), at, g).unwrap();
    }
    for note in &d.notes {
        println!("{} {} {}: {}", if note.ok { "ok " } else { "BAD" }, note.unit, note.what, note.says);
    }
    println!("{} units, {n} pieces, {took:?}", d.units.len());
    let scale: f64 = a.get(3).map_or(1.0, |s| s.parse().unwrap());
    let opts = RasterExportOptions { ppi: 72.0 * scale, background: Some([255; 3]), ..Default::default() };
    let png =
        vansoncraft_render::Renderer::new().export_region(&doc, Rect::new(0.0, 0.0, scene.width, scene.height), RasterFormat::Png, &opts).unwrap();
    std::fs::write(&a[2], png).unwrap();
}
