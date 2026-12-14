//! Native Rust DenseNet201 Skin Condition inference + `dsh-rs` ToolRegistry integration.

pub mod dsh_registry;
pub mod engine;
pub mod preprocess;

pub use dsh_registry::{
    register_skin_tools, skin_dynamic_tool_specs, skin_tools_plugin, TOOL_SKIN_ANALYZE,
    TOOL_SKIN_CONDITIONS,
};
pub use engine::{
    BenchmarkMetrics, SkinAnalysisResult, SkinClassEntry, SkinEngine, SkinError, SkinModelMetadata,
    SkinPrediction, SupportedConditionsResult,
};
