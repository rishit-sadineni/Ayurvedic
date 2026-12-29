//! Standalone CLI runner to test Agent A1 (Input Processing) independently with dummy or sample files.
//!
//! Usage examples (run from `rust-backend/`):
//!   cargo run --offline --bin test_a1_cli -- --text "  itchy red rash on arm  "
//!   cargo run --offline --bin test_a1_cli -- --plant ..\samples\neem_leaf_LEAF_03829.jpg --text "neem leaf"
//!   cargo run --offline --bin test_a1_cli -- --plant ..\samples\neem_leaf_LEAF_03829.jpg --skin ..\samples\eczema_skin_SKIN_00007.jpg --text "itching"

use std::env;
use std::fs;
use std::path::Path;

use ayurvedic_rust_backend::agents::a1::run_a1;

fn guess_mime(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png".into()),
        "jpg" | "jpeg" => Some("image/jpeg".into()),
        "webp" => Some("image/webp".into()),
        "bmp" => Some("image/bmp".into()),
        _ => Some(format!("application/x-{ext}")),
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut plant_path: Option<String> = None;
    let mut skin_path: Option<String> = None;
    let mut text: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--plant" if i + 1 < args.len() => {
                plant_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--skin" if i + 1 < args.len() => {
                skin_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--text" if i + 1 < args.len() => {
                text = Some(args[i + 1].clone());
                i += 2;
            }
            "--help" | "-h" => {
                println!(
                    "Usage: test_a1_cli [--plant <path>] [--skin <path>] [--text <symptom text>]"
                );
                return;
            }
            other => {
                eprintln!("Unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }

    let plant_bytes = plant_path
        .as_ref()
        .map(|p| fs::read(p).expect("Failed to read plant image"));
    let plant_name = plant_path
        .as_ref()
        .and_then(|p| Path::new(p).file_name())
        .and_then(|n| n.to_str())
        .map(|s| s.to_string());
    let plant_mime = plant_path.as_ref().and_then(|p| guess_mime(Path::new(p)));

    let skin_bytes = skin_path
        .as_ref()
        .map(|p| fs::read(p).expect("Failed to read skin image"));
    let skin_name = skin_path
        .as_ref()
        .and_then(|p| Path::new(p).file_name())
        .and_then(|n| n.to_str())
        .map(|s| s.to_string());
    let skin_mime = skin_path.as_ref().and_then(|p| guess_mime(Path::new(p)));

    let out = run_a1(
        plant_bytes.as_deref(),
        plant_name.as_deref(),
        plant_mime.as_deref(),
        skin_bytes.as_deref(),
        skin_name.as_deref(),
        skin_mime.as_deref(),
        text.as_deref(),
        None,
    );

    println!(
        "{}",
        serde_json::to_string_pretty(&out).expect("serialize A1Output")
    );
    if !out.valid {
        std::process::exit(1);
    }
}
