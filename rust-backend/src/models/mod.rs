//! Shared ONNX Runtime environment and ML inference engines (DenseNet201 + BioCLIP 2.5 + PlantDomainNet).

pub mod bioclip;
pub mod plant_domain;
pub mod skin;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use image::DynamicImage;

use ort::environment::Environment;
use ort::ep;

#[derive(Clone)]
struct CachedOrtEnv {
    env: Environment,
    dylib_path: Option<PathBuf>,
}

static GLOBAL_ORT_ENV: OnceLock<CachedOrtEnv> = OnceLock::new();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrtDylibResolution {
    Explicit(PathBuf),
    Discovered(PathBuf),
    DefaultSearch,
}

fn platform_ort_dylib_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "onnxruntime.dll"
    } else if cfg!(target_os = "macos") {
        "libonnxruntime.dylib"
    } else {
        "libonnxruntime.so"
    }
}

fn paths_match(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

/// Resolve the ONNX Runtime shared library path deterministically without touching global state.
/// When `explicit_ort_dylib_path` is provided and non-empty after trimming, it must exist as a file
/// and never falls back to another runtime.
pub fn resolve_ort_dylib_path(
    preferred_model_dir: &Path,
    explicit_ort_dylib_path: Option<&str>,
) -> Result<OrtDylibResolution, String> {
    if let Some(raw_path) = explicit_ort_dylib_path {
        let trimmed = raw_path.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if !p.exists() {
                return Err(format!(
                    "ORT_DYLIB_PATH '{}' does not exist; ONNX Runtime is unavailable.",
                    p.display()
                ));
            }
            if !p.is_file() {
                return Err(format!(
                    "ORT_DYLIB_PATH '{}' is not a file; ONNX Runtime is unavailable.",
                    p.display()
                ));
            }
            return Ok(OrtDylibResolution::Explicit(p));
        }
    }

    let dll_name = platform_ort_dylib_name();
    let candidate_dll = preferred_model_dir.join(dll_name);
    let sibling_bioclip_dll = preferred_model_dir
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|root| {
            root.join("bioclip_2_5_ayurvedic")
                .join("models")
                .join("onnx")
                .join(dll_name)
        });
    let repo_bioclip_dll = PathBuf::from("bioclip_2_5_ayurvedic")
        .join("models")
        .join("onnx")
        .join(dll_name);
    let parent_repo_bioclip_dll = PathBuf::from("..")
        .join("bioclip_2_5_ayurvedic")
        .join("models")
        .join("onnx")
        .join(dll_name);

    let resolved_dll = [
        Some(candidate_dll),
        sibling_bioclip_dll,
        Some(repo_bioclip_dll),
        Some(parent_repo_bioclip_dll),
    ]
    .into_iter()
    .flatten()
    .find(|p| p.is_file());

    Ok(match resolved_dll {
        Some(dll_path) => OrtDylibResolution::Discovered(dll_path),
        None => OrtDylibResolution::DefaultSearch,
    })
}

/// Verify whether an already-initialized process-global ONNX Runtime matches a new resolution.
/// Rejects silent fallback when an explicit `ORT_DYLIB_PATH` differs from the cached runtime.
pub fn check_cached_ort_env_compatibility(
    cached_path: Option<&Path>,
    resolution: &OrtDylibResolution,
) -> Result<(), String> {
    match resolution {
        OrtDylibResolution::Explicit(requested) => match cached_path {
            Some(existing) if paths_match(existing, requested) => Ok(()),
            Some(existing) => Err(format!(
                "ONNX Runtime is already initialized from '{}'; cannot switch to explicit ORT_DYLIB_PATH '{}'.",
                existing.display(),
                requested.display()
            )),
            None => Err(format!(
                "ONNX Runtime is already initialized via default system search; cannot guarantee explicit ORT_DYLIB_PATH '{}'.",
                requested.display()
            )),
        },
        OrtDylibResolution::Discovered(_) | OrtDylibResolution::DefaultSearch => Ok(()),
    }
}

pub fn get_or_init_ort_env_with_override(
    preferred_model_dir: &Path,
    explicit_ort_dylib_path: Option<&str>,
) -> Result<Environment, String> {
    let resolution = resolve_ort_dylib_path(preferred_model_dir, explicit_ort_dylib_path)?;

    if let Some(cached) = GLOBAL_ORT_ENV.get() {
        check_cached_ort_env_compatibility(cached.dylib_path.as_deref(), &resolution)?;
        return Ok(cached.env.clone());
    }

    let (builder, cached_path) = match &resolution {
        OrtDylibResolution::Explicit(dll_path) | OrtDylibResolution::Discovered(dll_path) => (
            ort::init_from(dll_path).map_err(|e| e.to_string())?,
            Some(dll_path.clone()),
        ),
        OrtDylibResolution::DefaultSearch => (
            ort::init_from(platform_ort_dylib_name()).map_err(|e| e.to_string())?,
            None,
        ),
    };

    let env = builder
        .with_name("ayurvedic-rust-backend")
        .with_execution_providers([ep::CPU::default().build()])
        .build()
        .map_err(|e| e.to_string())?;

    let _ = GLOBAL_ORT_ENV.set(CachedOrtEnv {
        env: env.clone(),
        dylib_path: cached_path,
    });
    if let Some(cached) = GLOBAL_ORT_ENV.get() {
        check_cached_ort_env_compatibility(cached.dylib_path.as_deref(), &resolution)?;
        return Ok(cached.env.clone());
    }
    Ok(env)
}

pub fn get_or_init_ort_env(preferred_model_dir: &Path) -> Result<Environment, String> {
    let env_path = std::env::var("ORT_DYLIB_PATH").ok();
    get_or_init_ort_env_with_override(preferred_model_dir, env_path.as_deref())
}

pub fn softmax(logits: &[f32]) -> Vec<f32> {
    if logits.is_empty() {
        return Vec::new();
    }
    let max_v = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = logits.iter().map(|&v| (v - max_v).exp()).collect();
    let sum: f32 = exps.iter().sum();
    if sum <= 0.0 {
        return vec![0.0; logits.len()];
    }
    exps.into_iter().map(|e| e / sum).collect()
}

pub fn round4(val: f32) -> f32 {
    (val * 10000.0).round() / 10000.0
}

/// Read JPEG EXIF Orientation tag (1..8) from APP1 header without external crate dependencies.
pub fn read_jpeg_exif_orientation(bytes: &[u8]) -> u16 {
    if bytes.len() < 12 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return 1;
    }
    let mut pos = 2usize;
    while pos + 4 <= bytes.len() {
        if bytes[pos] != 0xFF {
            break;
        }
        let marker = bytes[pos + 1];
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if marker == 0x00 || (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            pos += 2;
            continue;
        }
        let seg_len = u16::from_be_bytes([bytes[pos + 2], bytes[pos + 3]]) as usize;
        if seg_len < 2 || pos + 2 + seg_len > bytes.len() {
            break;
        }
        if marker == 0xE1 && seg_len >= 14 && &bytes[pos + 4..pos + 10] == b"Exif\0\0" {
            let tiff = &bytes[pos + 10..pos + 2 + seg_len];
            if tiff.len() < 8 {
                return 1;
            }
            let le = match &tiff[0..2] {
                b"II" => true,
                b"MM" => false,
                _ => return 1,
            };
            let rd_u16 = |b: &[u8]| -> u16 {
                if le {
                    u16::from_le_bytes([b[0], b[1]])
                } else {
                    u16::from_be_bytes([b[0], b[1]])
                }
            };
            let rd_u32 = |b: &[u8]| -> u32 {
                if le {
                    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
                } else {
                    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
                }
            };
            let ifd0 = rd_u32(&tiff[4..8]) as usize;
            if ifd0 + 2 > tiff.len() {
                return 1;
            }
            let count = rd_u16(&tiff[ifd0..ifd0 + 2]) as usize;
            for i in 0..count {
                let ent = ifd0 + 2 + i * 12;
                if ent + 12 > tiff.len() {
                    break;
                }
                if rd_u16(&tiff[ent..ent + 2]) == 0x0112 {
                    return rd_u16(&tiff[ent + 8..ent + 10]);
                }
            }
            return 1;
        }
        pos += 2 + seg_len;
    }
    1
}

/// Decode image bytes and normalize smartphone JPEG EXIF orientation (`1..8`).
pub fn decode_image_with_exif(bytes: &[u8]) -> Result<DynamicImage, String> {
    let img =
        image::load_from_memory(bytes).map_err(|e| format!("Failed to decode image bytes: {e}"))?;
    let orient = read_jpeg_exif_orientation(bytes);
    Ok(match orient {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    #[test]
    fn test_resolve_ort_dylib_path_explicit_nonexistent_never_falls_back() {
        let tmp = tempfile::tempdir().unwrap();
        let discovered_dll = tmp.path().join(platform_ort_dylib_name());
        File::create(&discovered_dll).unwrap();

        let missing = tmp.path().join("missing_ort.dll");
        let err = resolve_ort_dylib_path(tmp.path(), Some(missing.to_str().unwrap())).unwrap_err();
        assert!(err.contains("does not exist"));

        // Passing a directory rather than a library file also returns a clear error.
        let dir_err =
            resolve_ort_dylib_path(tmp.path(), Some(tmp.path().to_str().unwrap())).unwrap_err();
        assert!(dir_err.contains("not a file"));
    }

    #[test]
    fn test_resolve_ort_dylib_path_empty_uses_auto_discovery_and_explicit_file_succeeds() {
        let tmp = tempfile::tempdir().unwrap();
        let discovered_dll = tmp.path().join(platform_ort_dylib_name());
        File::create(&discovered_dll).unwrap();

        // Empty or whitespace override preserves normal automatic runtime discovery.
        assert_eq!(
            resolve_ort_dylib_path(tmp.path(), Some("   ")).unwrap(),
            OrtDylibResolution::Discovered(discovered_dll.clone())
        );
        assert_eq!(
            resolve_ort_dylib_path(tmp.path(), None).unwrap(),
            OrtDylibResolution::Discovered(discovered_dll)
        );

        let custom_dll = tmp.path().join("custom_onnxruntime.dll");
        File::create(&custom_dll).unwrap();
        assert_eq!(
            resolve_ort_dylib_path(tmp.path(), Some(custom_dll.to_str().unwrap())).unwrap(),
            OrtDylibResolution::Explicit(custom_dll)
        );

        let empty_dir = tempfile::tempdir().unwrap();
        let resolved_empty = resolve_ort_dylib_path(empty_dir.path(), None).unwrap();
        let fallback_repo_dll = PathBuf::from("..")
            .join("bioclip_2_5_ayurvedic")
            .join("models")
            .join("onnx")
            .join(platform_ort_dylib_name());
        if fallback_repo_dll.is_file() {
            assert_eq!(
                resolved_empty,
                OrtDylibResolution::Discovered(fallback_repo_dll)
            );
        } else {
            assert_eq!(resolved_empty, OrtDylibResolution::DefaultSearch);
        }
    }

    #[test]
    fn test_check_cached_ort_env_compatibility_handles_mismatches() {
        let tmp = tempfile::tempdir().unwrap();
        let path_a = tmp.path().join("ort_a.dll");
        let path_b = tmp.path().join("ort_b.dll");
        File::create(&path_a).unwrap();
        File::create(&path_b).unwrap();

        // Matching explicit path reuses cached runtime cleanly.
        assert!(check_cached_ort_env_compatibility(
            Some(&path_a),
            &OrtDylibResolution::Explicit(path_a.clone())
        )
        .is_ok());

        // Different explicit path is rejected rather than silently using path_a.
        let mismatch_err = check_cached_ort_env_compatibility(
            Some(&path_a),
            &OrtDylibResolution::Explicit(path_b.clone()),
        )
        .unwrap_err();
        assert!(mismatch_err.contains("already initialized"));

        // Cached default-search runtime cannot silently claim an explicit path was used.
        let default_err =
            check_cached_ort_env_compatibility(None, &OrtDylibResolution::Explicit(path_b))
                .unwrap_err();
        assert!(default_err.contains("default system search"));

        // Unset/empty override (auto-discovery) reuses cached runtime cleanly.
        assert!(check_cached_ort_env_compatibility(
            Some(&path_a),
            &OrtDylibResolution::DefaultSearch
        )
        .is_ok());
        assert!(check_cached_ort_env_compatibility(
            Some(&path_a),
            &OrtDylibResolution::Discovered(path_a.clone())
        )
        .is_ok());
    }

    #[test]
    fn test_get_or_init_ort_env_with_override_rejects_invalid_explicit_paths_without_env_mutation()
    {
        let tmp = tempfile::tempdir().unwrap();
        let discovered_dll = tmp.path().join(platform_ort_dylib_name());
        File::create(&discovered_dll).unwrap();

        let missing = tmp.path().join("missing_explicit_ort.dll");
        let missing_err =
            get_or_init_ort_env_with_override(tmp.path(), Some(missing.to_str().unwrap()))
                .unwrap_err();
        assert!(missing_err.contains("does not exist"));

        let dir_err =
            get_or_init_ort_env_with_override(tmp.path(), Some(tmp.path().to_str().unwrap()))
                .unwrap_err();
        assert!(dir_err.contains("not a file"));

        // An invalid/corrupt explicit file must fail cleanly (either dlopen error if uninitialized,
        // or cached-runtime mismatch if GLOBAL_ORT_ENV was already initialized by another test).
        let dummy_dll = tmp.path().join("invalid_explicit_ort.dll");
        File::create(&dummy_dll).unwrap();
        let dummy_err =
            get_or_init_ort_env_with_override(tmp.path(), Some(dummy_dll.to_str().unwrap()))
                .unwrap_err();
        assert!(!dummy_err.is_empty());
    }
}
