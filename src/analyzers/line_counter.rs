// Line counter for code files
//
// Counts total lines of code and number of code files in a directory.
// Reference: internal/analysis/analyzers/line_counter.go:23-75

use anyhow::Result;
use std::path::Path;
use walkdir::WalkDir;

/// Counts lines of code and files in a directory.
///
/// Returns (total_lines, file_count) for all supported code files.
/// Skips .git directory and non-code files.
pub fn count_lines(path: &Path) -> Result<(i64, i64)> {
    let mut total_lines = 0;
    let mut file_count = 0;

    for entry in WalkDir::new(path).into_iter().filter_entry(|e| {
        // Skip .git directory
        !e.path().components().any(|c| c.as_os_str() == ".git")
    }) {
        let entry = entry?;
        if entry.file_type().is_file() {
            if let Some(ext) = entry.path().extension() {
                if is_code_file(ext) {
                    let content = std::fs::read(entry.path())?;
                    let lines = content.iter().filter(|&&b| b == b'\n').count() as i64;
                    total_lines += lines;
                    file_count += 1;
                }
            }
        }
    }

    Ok((total_lines, file_count))
}

/// Checks if a file extension is a supported code file.
fn is_code_file(ext: &std::ffi::OsStr) -> bool {
    matches!(
        ext.to_str(),
        Some("go" | "js" | "ts" | "tsx" | "jsx" | "py" | "java" | "cs" | "c" | "cpp" | "h" | "rb" | "php")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn test_count_lines_empty_dir() {
        let dir = TempDir::new().unwrap();
        let (lines, files) = count_lines(dir.path()).unwrap();
        assert_eq!(lines, 0);
        assert_eq!(files, 0);
    }

    #[test]
    fn test_count_lines_go_files() {
        let dir = TempDir::new().unwrap();

        // Create a Go file with 5 lines
        let go_file = dir.path().join("test.go");
        let mut f = File::create(&go_file).unwrap();
        writeln!(f, "package main").unwrap();
        writeln!(f, "").unwrap();
        writeln!(f, "func main() {{").unwrap();
        writeln!(f, "    println!(\"Hello\")").unwrap();
        writeln!(f, "}}").unwrap();

        let (lines, files) = count_lines(dir.path()).unwrap();
        assert_eq!(files, 1);
        assert_eq!(lines, 5);
    }

    #[test]
    fn test_count_lines_mixed_files() {
        let dir = TempDir::new().unwrap();

        // Create Go file
        let go_file = dir.path().join("test.go");
        let mut f = File::create(&go_file).unwrap();
        writeln!(f, "package main").unwrap();

        // Create Python file
        let py_file = dir.path().join("test.py");
        let mut f = File::create(&py_file).unwrap();
        writeln!(f, "def main():").unwrap();
        writeln!(f, "    pass").unwrap();

        // Create README (should be ignored)
        let readme = dir.path().join("README.md");
        let mut f = File::create(&readme).unwrap();
        writeln!(f, "# Test").unwrap();

        let (lines, files) = count_lines(dir.path()).unwrap();
        assert_eq!(files, 2); // Only .go and .py counted
        assert_eq!(lines, 3); // 1 line in go + 2 lines in py
    }

    #[test]
    fn test_count_lines_skips_git() {
        let dir = TempDir::new().unwrap();

        // Create .git directory with a file (should be skipped)
        let git_dir = dir.path().join(".git");
        fs::create_dir(&git_dir).unwrap();
        let config_file = git_dir.join("config");
        let mut f = File::create(&config_file).unwrap();
        writeln!(f, "[core]").unwrap();

        // Create regular Go file
        let go_file = dir.path().join("test.go");
        let mut f = File::create(&go_file).unwrap();
        writeln!(f, "package main").unwrap();

        let (lines, files) = count_lines(dir.path()).unwrap();
        assert_eq!(files, 1); // Only .go counted, .git ignored
        assert_eq!(lines, 1);
    }

    #[test]
    fn test_is_code_file() {
        use std::ffi::OsStr;

        assert!(is_code_file(OsStr::new("go")));
        assert!(is_code_file(OsStr::new("py")));
        assert!(is_code_file(OsStr::new("js")));
        assert!(is_code_file(OsStr::new("ts")));
        assert!(is_code_file(OsStr::new("cpp")));
        assert!(is_code_file(OsStr::new("h")));

        assert!(!is_code_file(OsStr::new("md")));
        assert!(!is_code_file(OsStr::new("txt")));
        assert!(!is_code_file(OsStr::new("json")));
    }
}
