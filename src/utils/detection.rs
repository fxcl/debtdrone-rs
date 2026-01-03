// Language detection by file extension
//
// Detects programming languages used in a codebase and calculates
// the byte distribution per language. Primary language is determined
// by the largest byte count.
// Reference: internal/analysis/language_detector.go

use anyhow::Result;
use std::collections::HashMap;
use std::path::Path;
use walkdir::WalkDir;

/// Language statistics for a codebase.
#[derive(Debug, Clone)]
pub struct LanguageStats {
    /// Map of language name to total bytes
    pub languages: HashMap<String, u64>,
    /// Primary language (largest byte count)
    pub primary: String,
}

/// Detects languages used in a codebase by analyzing file extensions.
///
/// Walks the directory, skips ignored directories (.git, node_modules, etc.),
/// and calculates byte distribution per language.
pub fn detect_languages(path: &Path) -> Result<LanguageStats> {
    let mut lang_bytes: HashMap<String, u64> = HashMap::new();

    for entry in WalkDir::new(path).into_iter().filter_entry(|e| !is_ignored(e)) {
        let entry = entry?;
        if entry.file_type().is_file() {
            if let Some(lang) = detect_by_extension(entry.path()) {
                let size = entry.metadata()?.len();
                *lang_bytes.entry(lang).or_insert(0) += size;
            }
        }
    }

    let primary = lang_bytes
        .iter()
        .max_by_key(|(_, &bytes)| bytes)
        .map(|(lang, _)| lang.clone())
        .unwrap_or_else(|| "Unknown".to_string());

    Ok(LanguageStats {
        languages: lang_bytes,
        primary,
    })
}

/// Detects the programming language based on file extension.
fn detect_by_extension(path: &Path) -> Option<String> {
    path.extension()?.to_str().and_then(|ext| match ext {
        "go" => Some("Go".to_string()),
        "py" => Some("Python".to_string()),
        "js" => Some("JavaScript".to_string()),
        "ts" | "tsx" => Some("TypeScript".to_string()),
        "jsx" => Some("JavaScript".to_string()),
        "rs" => Some("Rust".to_string()),
        "java" => Some("Java".to_string()),
        "kt" | "kts" => Some("Kotlin".to_string()),
        "c" | "cpp" | "cc" | "cxx" | "c++" | "h" | "hpp" | "hxx" | "h++" => {
            Some("C/C++".to_string())
        }
        "cs" => Some("C#".to_string()),
        "php" => Some("PHP".to_string()),
        "rb" => Some("Ruby".to_string()),
        "swift" => Some("Swift".to_string()),
        _ => None,
    })
}

/// Checks if a directory entry should be ignored during language detection.
fn is_ignored(entry: &walkdir::DirEntry) -> bool {
    entry.path().components().any(|c| {
        c.as_os_str() == ".git"
            || c.as_os_str() == "node_modules"
            || c.as_os_str() == "vendor"
            || c.as_os_str() == "target"
            || c.as_os_str() == "__pycache__"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_detect_languages_empty() {
        let dir = TempDir::new().unwrap();
        let stats = detect_languages(dir.path()).unwrap();
        assert_eq!(stats.primary, "Unknown");
        assert!(stats.languages.is_empty());
    }

    #[test]
    fn test_detect_languages_go() {
        let dir = TempDir::new().unwrap();

        let go_file = dir.path().join("main.go");
        let mut f = File::create(&go_file).unwrap();
        writeln!(f, "package main").unwrap();

        let stats = detect_languages(dir.path()).unwrap();
        assert_eq!(stats.primary, "Go");
        assert_eq!(stats.languages.len(), 1);
        assert!(stats.languages.contains_key("Go"));
    }

    #[test]
    fn test_detect_languages_mixed() {
        let dir = TempDir::new().unwrap();

        // Create Go file
        let go_file = dir.path().join("main.go");
        let mut f = File::create(&go_file).unwrap();
        writeln!(f, "package main").unwrap();

        // Create Python file
        let py_file = dir.path().join("test.py");
        let mut f = File::create(&py_file).unwrap();
        writeln!(f, "print('hello')").unwrap();

        let stats = detect_languages(dir.path()).unwrap();
        assert_eq!(stats.languages.len(), 2);
        assert!(stats.languages.contains_key("Go"));
        assert!(stats.languages.contains_key("Python"));
        // Either Go or Python could be primary depending on file size
        assert!(stats.primary == "Go" || stats.primary == "Python");
    }

    #[test]
    fn test_detect_languages_primary_by_bytes() {
        let dir = TempDir::new().unwrap();

        // Create small Go file
        let go_file = dir.path().join("main.go");
        let mut f = File::create(&go_file).unwrap();
        writeln!(f, "package main").unwrap();

        // Create larger Python file
        let py_file = dir.path().join("test.py");
        let mut f = File::create(&py_file).unwrap();
        for _ in 0..10 {
            writeln!(f, "print('hello')").unwrap();
        }

        let stats = detect_languages(dir.path()).unwrap();
        // Python should be primary (larger file)
        assert_eq!(stats.primary, "Python");
    }

    #[test]
    fn test_detect_by_extension() {
        assert_eq!(detect_by_extension(Path::new("test.go")), Some("Go".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.py")), Some("Python".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.ts")), Some("TypeScript".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.tsx")), Some("TypeScript".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.js")), Some("JavaScript".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.jsx")), Some("JavaScript".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.rs")), Some("Rust".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.java")), Some("Java".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.kt")), Some("Kotlin".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.cpp")), Some("C/C++".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.h")), Some("C/C++".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.cs")), Some("C#".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.php")), Some("PHP".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.rb")), Some("Ruby".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.swift")), Some("Swift".to_string()));
        assert_eq!(detect_by_extension(Path::new("test.md")), None);
        assert_eq!(detect_by_extension(Path::new("test.txt")), None);
    }

    #[test]
    fn test_is_ignored() {
        let dir = TempDir::new().unwrap();

        // Create files in various directories
        let git_dir = dir.path().join(".git");
        fs::create_dir(&git_dir).unwrap();
        let git_file = git_dir.join("config");
        File::create(&git_file).unwrap();

        let node_modules = dir.path().join("node_modules");
        fs::create_dir(&node_modules).unwrap();
        let js_file = node_modules.join("package.json");
        File::create(&js_file).unwrap();

        let vendor_dir = dir.path().join("vendor");
        fs::create_dir(&vendor_dir).unwrap();
        let go_file = vendor_dir.join("lib.go");
        File::create(&go_file).unwrap();

        // Create regular file
        let main_go = dir.path().join("main.go");
        File::create(&main_go).unwrap();

        let stats = detect_languages(dir.path()).unwrap();
        // Only main.go should be counted, files in ignored dirs should not
        assert_eq!(stats.languages.len(), 1);
        assert!(stats.languages.contains_key("Go"));
    }

    #[test]
    fn test_detect_languages_all_extensions() {
        let dir = TempDir::new().unwrap();

        // Create files for each supported extension
        let extensions = vec![
            ("go", "Go"),
            ("py", "Python"),
            ("js", "JavaScript"),
            ("ts", "TypeScript"),
            ("rs", "Rust"),
            ("java", "Java"),
            ("kt", "Kotlin"),
            ("cpp", "C/C++"),
            ("cs", "C#"),
            ("php", "PHP"),
            ("rb", "Ruby"),
        ];

        for (ext, _lang) in &extensions {
            let file_path = dir.path().join(format!("test.{}", ext));
            File::create(&file_path).unwrap();
        }

        let stats = detect_languages(dir.path()).unwrap();
        // All languages should be detected
        for (_ext, lang) in &extensions {
            assert!(stats.languages.contains_key(*lang), "Missing language: {}", lang);
        }
    }
}
