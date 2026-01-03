// Core analyzer trait
//
// This module defines the core analyzer interface that all language-specific
// analyzers must implement.

use anyhow::Result;

/// Language-specific complexity analyzer
pub trait LanguageAnalyzer: Send + Sync {
    /// Returns the language name (e.g., "Python", "Go")
    fn language(&self) -> &str;

    /// Returns file extensions supported by this analyzer
    fn extensions(&self) -> &[&str];

    /// Analyzes a single file and returns complexity metrics
    fn analyze_file(
        &self,
        path: &std::path::Path,
        content: &[u8],
    ) -> Result<Vec<crate::models::complexity::ComplexityMetric>>;
}
