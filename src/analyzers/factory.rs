// Analyzer factory
//
// Creates language-specific analyzers based on file extensions.
// Reference: internal/analysis/analyzers/factory.go

use anyhow::Result;
use std::path::Path;
use std::sync::Arc;

use crate::analyzers::csharp::CSharpAnalyzer;
use crate::analyzers::go::GoAnalyzer;
use crate::analyzers::javascript::JavaScriptAnalyzer;
use crate::analyzers::php::PhpAnalyzer;
use crate::analyzers::python::PythonAnalyzer;
use crate::analyzers::ruby::RubyAnalyzer;
use crate::analyzers::rust::RustAnalyzer;
use crate::core::analyzer::LanguageAnalyzer;
use crate::models::complexity::ComplexityThresholds;

/// Creates an analyzer for a specific language.
///
/// Returns None if the language is not supported.
pub fn create_analyzer(
    language: &str,
    thresholds: &ComplexityThresholds,
) -> Result<Option<Arc<dyn LanguageAnalyzer>>> {
    let analyzer: Arc<dyn LanguageAnalyzer> = match language.to_lowercase().as_str() {
        "go" => Arc::new(GoAnalyzer::new(thresholds.clone())?),
        "python" => Arc::new(PythonAnalyzer::new(thresholds.clone())?),
        "javascript" => Arc::new(JavaScriptAnalyzer::new(thresholds.clone())?),
        "rust" => Arc::new(RustAnalyzer::new(thresholds.clone())?),
        "c#" | "csharp" => Arc::new(CSharpAnalyzer::new(thresholds.clone())?),
        "php" => Arc::new(PhpAnalyzer::new(thresholds.clone())?),
        "ruby" => Arc::new(RubyAnalyzer::new(thresholds.clone())?),
        // Swift blocked by tree-sitter version incompatibility
        "swift" => return Ok(None),
        _ => return Ok(None),
    };

    Ok(Some(analyzer))
}

/// Creates an analyzer based on file extension.
///
/// Maps extensions to languages and creates the appropriate analyzer.
/// Returns None if the extension is not supported.
pub fn analyzer_for_extension(
    ext: &str,
    thresholds: &ComplexityThresholds,
) -> Result<Option<Arc<dyn LanguageAnalyzer>>> {
    let language = match ext {
        "go" => "go",
        "py" => "python",
        "js" | "jsx" => "javascript",
        "ts" | "tsx" => "javascript", // TypeScript handled by JavaScript analyzer
        "rs" => "rust",
        "cs" => "c#",
        "php" => "php",
        "rb" => "ruby",
        "swift" => "swift", // Will return None due to tree-sitter incompatibility
        _ => return Ok(None),
    };

    create_analyzer(language, thresholds)
}

/// Creates an analyzer based on file path.
///
/// Extracts the extension from the path and creates the appropriate analyzer.
/// Returns None if the file has no supported extension.
pub fn analyzer_for_path(
    path: &Path,
    thresholds: &ComplexityThresholds,
) -> Result<Option<Arc<dyn LanguageAnalyzer>>> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    analyzer_for_extension(ext, thresholds)
}

/// Returns all supported file extensions.
///
/// Useful for filtering files before analysis.
pub fn supported_extensions() -> Vec<&'static str> {
    vec![
        "go", "py", "js", "jsx", "ts", "tsx", "rs", "cs", "php", "rb",
        // "swift", // Swift blocked by tree-sitter version incompatibility
    ]
}

/// Checks if a file extension is supported.
pub fn is_supported_extension(ext: &str) -> bool {
    supported_extensions().contains(&ext)
}

/// Checks if a file path has a supported extension.
pub fn is_supported_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(is_supported_extension)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_supported_extensions() {
        let exts = supported_extensions();
        assert!(exts.contains(&"go"));
        assert!(exts.contains(&"py"));
        assert!(exts.contains(&"js"));
        assert!(exts.contains(&"rs"));
        assert!(exts.contains(&"cs"));
        assert!(exts.contains(&"php"));
        assert!(exts.contains(&"rb"));
    }

    #[test]
    fn test_is_supported_extension() {
        assert!(is_supported_extension("go"));
        assert!(is_supported_extension("py"));
        assert!(is_supported_extension("js"));
        assert!(is_supported_extension("rs"));
        assert!(is_supported_extension("cs"));
        assert!(is_supported_extension("php"));
        assert!(is_supported_extension("rb"));

        assert!(!is_supported_extension("txt"));
        assert!(!is_supported_extension("md"));
        assert!(!is_supported_extension(""));
    }

    #[test]
    fn test_is_supported_path() {
        assert!(is_supported_path(Path::new("main.go")));
        assert!(is_supported_path(Path::new("test.py")));
        assert!(is_supported_path(Path::new("app.js")));
        assert!(is_supported_path(Path::new("lib.rs")));
        assert!(is_supported_path(Path::new("app.cs")));
        assert!(is_supported_path(Path::new("index.php")));
        assert!(is_supported_path(Path::new("main.rb")));

        assert!(!is_supported_path(Path::new("README.md")));
        assert!(!is_supported_path(Path::new("config.txt")));
        assert!(!is_supported_path(Path::new("Makefile")));
        assert!(!is_supported_path(Path::new("noextension")));
    }

    #[test]
    fn test_create_analyzer_go() {
        let thresholds = ComplexityThresholds::default();
        let analyzer = create_analyzer("go", &thresholds);
        assert!(analyzer.is_ok());
        let analyzer = analyzer.unwrap();
        assert!(analyzer.is_some());
        assert_eq!(analyzer.unwrap().language(), "Go");
    }

    #[test]
    fn test_create_analyzer_python() {
        let thresholds = ComplexityThresholds::default();
        let analyzer = create_analyzer("python", &thresholds);
        assert!(analyzer.is_ok());
        let analyzer = analyzer.unwrap();
        assert!(analyzer.is_some());
        assert_eq!(analyzer.unwrap().language(), "Python");
    }

    #[test]
    fn test_create_analyzer_unsupported() {
        let thresholds = ComplexityThresholds::default();
        let analyzer = create_analyzer("unknown", &thresholds);
        assert!(analyzer.is_ok());
        assert!(analyzer.unwrap().is_none());
    }

    #[test]
    fn test_analyzer_for_extension_go() {
        let thresholds = ComplexityThresholds::default();
        let analyzer = analyzer_for_extension("go", &thresholds);
        assert!(analyzer.is_ok());
        let analyzer = analyzer.unwrap();
        assert!(analyzer.is_some());
        assert_eq!(analyzer.unwrap().language(), "Go");
    }

    #[test]
    fn test_analyzer_for_extension_javascript() {
        let thresholds = ComplexityThresholds::default();
        // Both js and jsx should work
        for ext in ["js", "jsx"] {
            let analyzer = analyzer_for_extension(ext, &thresholds);
            assert!(analyzer.is_ok());
            let analyzer = analyzer.unwrap();
            assert!(analyzer.is_some());
            assert_eq!(analyzer.unwrap().language(), "JavaScript");
        }
    }

    #[test]
    fn test_analyzer_for_extension_typescript() {
        let thresholds = ComplexityThresholds::default();
        // ts and tsx should use JavaScript analyzer
        for ext in ["ts", "tsx"] {
            let analyzer = analyzer_for_extension(ext, &thresholds);
            assert!(analyzer.is_ok());
            let analyzer = analyzer.unwrap();
            assert!(analyzer.is_some());
            assert_eq!(analyzer.unwrap().language(), "JavaScript");
        }
    }

    #[test]
    fn test_analyzer_for_extension_unsupported() {
        let thresholds = ComplexityThresholds::default();
        let analyzer = analyzer_for_extension("txt", &thresholds);
        assert!(analyzer.is_ok());
        assert!(analyzer.unwrap().is_none());
    }

    #[test]
    fn test_analyzer_for_path() {
        let thresholds = ComplexityThresholds::default();
        let path = Path::new("src/main.rs");
        let analyzer = analyzer_for_path(path, &thresholds);
        assert!(analyzer.is_ok());
        let analyzer = analyzer.unwrap();
        assert!(analyzer.is_some());
        assert_eq!(analyzer.unwrap().language(), "Rust");
    }

    #[test]
    fn test_analyzer_for_path_unsupported() {
        let thresholds = ComplexityThresholds::default();
        let path = Path::new("README.md");
        let analyzer = analyzer_for_path(path, &thresholds);
        assert!(analyzer.is_ok());
        assert!(analyzer.unwrap().is_none());
    }

    #[test]
    fn test_swift_returns_none() {
        let thresholds = ComplexityThresholds::default();
        let analyzer = create_analyzer("swift", &thresholds);
        assert!(analyzer.is_ok());
        // Swift should return None due to tree-sitter version incompatibility
        assert!(analyzer.unwrap().is_none());
    }
}
