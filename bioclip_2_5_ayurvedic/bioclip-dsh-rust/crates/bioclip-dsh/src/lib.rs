//! Native Rust BioCLIP 2.5 Huge inference + `dsh-rs` ToolRegistry integration.

pub mod dsh_registry;
pub mod engine;
pub mod preprocess;
pub mod tokenizer;

pub use dsh_registry::{
    bioclip_dynamic_tool_specs, bioclip_tools_plugin, register_bioclip_tools,
    TOOL_CLASSIFY_AYURVEDIC, TOOL_CLASSIFY_ZEROSHOT, TOOL_COMPARE_IMAGES,
};
pub use engine::{
    AyurvedicClassificationResult, BioClipEngine, BioClipError, ImageComparisonResult,
    ZeroShotClassificationResult,
};
