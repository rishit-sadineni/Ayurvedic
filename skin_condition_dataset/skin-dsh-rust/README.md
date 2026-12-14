# Skin Condition Classifier — Rust ONNX Inference & `dsh-rs` ToolRegistry Integration

Native Rust ONNX Runtime inference for the fine-tuned **DenseNet201 (`288×288`, 2-view TTA)** skin condition classifier (`12` dermatology categories), compatible with **`dsh-rs` (`0.2`) `ToolRegistry`** and **`dsh-plugin-contract` (`0.2`)** dynamic plugins.

## Workspace Crates

1. `crates/skin-dsh` — Library + CLI binary (`skin-dsh`)
   - Pure-Rust CatmullRom bicubic preprocessing & 2-view horizontal-flip TTA (`src/preprocess.rs`)
   - ONNX Runtime inference engine (`src/engine.rs`, CPU by default or `SKIN_USE_DIRECTML=1` for DirectML GPU)
   - Native `dsh_rs::tools::ToolRegistry`, `DynamicToolSpec`, & `cordis::Plugin` integration (`src/dsh_registry.rs`):
     - `skin_analyze_condition`
     - `skin_list_conditions`
2. `crates/dsh-plugin-skin` — Dynamic `cdylib` (`dsh_plugin_skin.dll`) implementing `dsh_plugin_exports` (`ABI_VERSION`) for `dsh plugin load`.

## Quick Start

### 1. Build Release Binaries & Plugin DLL
```powershell
cd skin-dsh-rust
cargo build --release
cargo test
```

### 2. Run CLI / DSH ToolRegistry Execution
```powershell
$env:SKIN_ONNX_DIR = "..\models\onnx"
.\target\release\skin-dsh.exe list-tools
.\target\release\skin-dsh.exe conditions
.\target\release\skin-dsh.exe analyze ..\images\test\COND_ACNE\SKIN_00527.jpg --top-k 3
```

### 3. Add to Your `dsh-rs` Rust LLM Harness
```rust
use std::path::PathBuf;
use std::sync::Arc;
use skin_dsh::{register_skin_tools, skin_tools_plugin, SkinEngine};

// Option A: Register directly on a dsh_rs::tools::ToolRegistry
let engine = Arc::new(SkinEngine::load("models/onnx")?);
register_skin_tools(&registry, engine);

// Option B: Load as a cordis Plugin into dsh-rs (injects TOOLS_SERVICE)
let plugin = skin_tools_plugin(PathBuf::from("models/onnx"));

// Option C: Dynamic plugin load in dsh CLI
// dsh plugin load skin-dsh-rust/target/release/dsh_plugin_skin.dll
```
