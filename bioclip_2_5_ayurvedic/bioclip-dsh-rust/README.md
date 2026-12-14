# BioCLIP 2.5 Huge — Rust Inference & `dsh-rs` Tool Registry Integration

Native Rust ONNX Runtime inference for **BioCLIP 2.5 Huge** (`imageomics/bioclip-2.5-vith14`, both base zero-shot and the fine-tuned **391-species Ayurvedic** model), compatible with the **DSH Harness (`dsh-rs` `0.2.0`) ToolRegistry** and **`dsh-plugin-contract` (`0.2.0`)** dynamic plugins.

## Workspace Crates

1. `crates/bioclip-dsh` — Library + CLI binary (`bioclip-dsh`)
   - Pure-Rust OpenCLIP BPE tokenizer (`src/tokenizer.rs`) & bicubic image preprocessor (`src/preprocess.rs`)
   - ONNX Runtime inference engine (`src/engine.rs`, CPU by default or `BIOCLIP_USE_DIRECTML=1` for DirectML GPU)
   - Native `dsh_rs::tools::ToolRegistry` & `cordis::Plugin` integration (`src/dsh_registry.rs`):
     - `bioclip_classify_ayurvedic`
     - `bioclip_classify_zeroshot`
     - `bioclip_compare_images`
2. `crates/dsh-plugin-bioclip` — Dynamic `cdylib` (`dsh_plugin_bioclip.dll`) implementing `dsh_plugin_exports` (`ABI_VERSION = 1`) for `dsh plugin load`.

## Quick Start

### 1. Build Release Binaries & Plugin DLL
```powershell
cd bioclip-dsh-rust
cargo build --release
```

### 2. Run CLI / DSH ToolRegistry Execution
```powershell
$env:BIOCLIP_ONNX_DIR = "..\models\onnx"
.\target\release\bioclip-dsh.exe list-tools
.\target\release\bioclip-dsh.exe classify ..\ayurvedic_repo\images\test\Azadirachta_indica\LEAF_03829.jpg --top-k 5
.\target\release\bioclip-dsh.exe zeroshot ..\ayurvedic_repo\images\test\Azadirachta_indica\LEAF_03829.jpg "Azadirachta indica (Neem),Aloe vera,Curcuma longa (Turmeric)"
```

### 3. Add to Your `dsh-rs` Rust LLM Harness
```rust
use std::path::PathBuf;
use std::sync::Arc;
use bioclip_dsh::{bioclip_tools_plugin, register_bioclip_tools, BioClipEngine};

// Option A: Register directly on a dsh_rs::tools::ToolRegistry
let engine = Arc::new(BioClipEngine::load("models/onnx")?);
register_bioclip_tools(&registry, engine);

// Option B: Load as a cordis Plugin into dsh-rs (injects TOOLS_SERVICE)
let plugin = bioclip_tools_plugin(PathBuf::from("models/onnx"));

// Option C: Dynamic plugin load in dsh CLI
// dsh plugin load bioclip-dsh-rust/target/release/dsh_plugin_bioclip.dll
```
