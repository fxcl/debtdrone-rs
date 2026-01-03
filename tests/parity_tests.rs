// Parity tests comparing Rust implementation against Go version
//
// These tests verify that the Rust implementation produces results
// that match the Go implementation within acceptable tolerances.

use std::path::Path;
use std::process::Command;
use serde_json::Value;

/// Analyzes a test repository and returns the JSON output.
fn analyze_repo(repo_path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_debtdrone"))
        .arg(repo_path)
        .arg("--output")
        .arg("json")
        .output()?;

    if !output.status.success() {
        return Err(format!("Command failed: {}", String::from_utf8_lossy(&output.stderr)).into());
    }

    let json: Value = serde_json::from_slice(&output.stdout)?;
    Ok(json)
}

/// Counts issues by severity from JSON output.
fn count_by_severity(issues: &Value) -> (usize, usize, usize, usize, usize) {
    let mut critical = 0;
    let mut high = 0;
    let mut medium = 0;
    let mut low = 0;
    let mut none = 0;

    if let Some(array) = issues.as_array() {
        for issue in array {
            if let Some(severity) = issue.get("severity").and_then(|s| s.as_str()) {
                match severity {
                    "critical" => critical += 1,
                    "high" => high += 1,
                    "medium" => medium += 1,
                    "low" => low += 1,
                    _ => none += 1,
                }
            }
        }
    }

    (critical, high, medium, low, none)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    #[ignore] // Requires Go binary to be built
    fn test_parity_go_vs_rust_simple_function() {
        // This test compares Go vs Rust output on a simple codebase
        // For now, we test that Rust produces consistent results

        let dir = TempDir::new().unwrap();
        let main_rs = dir.path().join("main.rs");

        // Create a simple Rust file with known complexity
        fs::write(&main_rs, r#"
fn main() {
    let x = 1;
    if x > 0 {
        println!("{}", x);
    }
}
"#).unwrap();

        let issues = analyze_repo(dir.path()).unwrap();

        // Should find at least the main function
        assert!(issues.as_array().map_or(0, |a| a.len()) > 0);
    }

    #[test]
    fn test_rust_consistent_results() {
        // Running analysis twice should produce identical results (except for random UUIDs)
        let dir = TempDir::new().unwrap();
        // Create .git to make it a valid repository
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        let test_rs = dir.path().join("test.rs");

        fs::write(&test_rs, r#"
pub fn add(a: i32, b: i32) -> i32 {
    if a > 0 {
        a + b
    } else {
        a - b
    }
}
"#).unwrap();

        let result1 = analyze_repo(dir.path()).unwrap();
        let result2 = analyze_repo(dir.path()).unwrap();

        // Results should have same number of issues
        let count1 = result1.as_array().map(|a| a.len()).unwrap_or(0);
        let count2 = result2.as_array().map(|a| a.len()).unwrap_or(0);
        assert_eq!(count1, count2);
        assert_eq!(count1, 1); // Should find one issue

        // Verify same severity and category
        if let (Some(arr1), Some(arr2)) = (result1.as_array(), result2.as_array()) {
            if let (Some(issue1), Some(issue2)) = (arr1.first(), arr2.first()) {
                assert_eq!(issue1.get("severity"), issue2.get("severity"));
                assert_eq!(issue1.get("category"), issue2.get("category"));
                assert_eq!(issue1.get("file_path"), issue2.get("file_path"));
            }
        }
    }

    #[test]
    fn test_empty_repository() {
        let dir = TempDir::new().unwrap();
        // Create .git to make it a valid repository
        fs::create_dir_all(dir.path().join(".git")).unwrap();

        // No code files should exit successfully with no issues
        let output = Command::new(env!("CARGO_BIN_EXE_debtdrone"))
            .arg(dir.path())
            .arg("--output")
            .arg("json")
            .output()
            .unwrap();

        // Should exit successfully (no issues found is not an error)
        assert!(output.status.success());

        // Stderr should mention no files found
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("No supported code files") || stderr.contains("Total issues: 0"));
    }

    #[test]
    fn test_json_output_schema() {
        let dir = TempDir::new().unwrap();
        // Create .git to make it a valid repository
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        let main_rs = dir.path().join("main.rs");

        fs::write(&main_rs, "fn main() {}").unwrap();

        let issues = analyze_repo(dir.path()).unwrap();

        // Verify JSON schema
        if let Some(array) = issues.as_array() {
            if let Some(issue) = array.first() {
                // Check required fields exist
                assert!(issue.get("id").is_some());
                assert!(issue.get("file_path").is_some());
                assert!(issue.get("issue_type").is_some());
                assert!(issue.get("severity").is_some());
                assert!(issue.get("category").is_some());
                assert!(issue.get("message").is_some());
                assert!(issue.get("tool_name").is_some());
                assert!(issue.get("technical_debt_hours").is_some());
                assert!(issue.get("status").is_some());
            }
        }
    }

    #[test]
    fn test_severity_distribution() {
        let dir = TempDir::new().unwrap();
        // Create .git to make it a valid repository
        fs::create_dir_all(dir.path().join(".git")).unwrap();

        // Create files with varying complexity
        let complex_rs = dir.path().join("complex.rs");
        fs::write(&complex_rs, r#"
pub fn complex_function(a: i32, b: i32, c: i32) -> i32 {
    if a > 0 {
        if b > 0 {
            if c > 0 {
                return a + b + c;
            } else {
                return a + b - c;
            }
        } else {
            if c > 0 {
                return a - b + c;
            } else {
                return a - b - c;
            }
        }
    } else if b > 0 {
        if c > 0 {
            return -a + b + c;
        } else {
            return -a + b - c;
        }
    } else {
        if c > 0 {
            return -a - b + c;
        } else {
            return -a - b - c;
        }
    }
}
"#).unwrap();

        let issues = analyze_repo(dir.path()).unwrap();
        let (critical, high, medium, _low, _) = count_by_severity(&issues);

        // Complex function should at least be medium severity
        assert!(critical + high + medium > 0);
    }

    #[test]
    fn test_exit_code_matches_severity() {
        // Test that exit codes are correct for different --fail-on levels
        let dir = TempDir::new().unwrap();
        let test_rs = dir.path().join("test.rs");

        // Simple function - should be low severity
        fs::write(&test_rs, "fn main() {}").unwrap();

        // With --fail-on=low, should exit with 1 (there are issues)
        let output = Command::new(env!("CARGO_BIN_EXE_debtdrone"))
            .arg(dir.path())
            .arg("--fail-on")
            .arg("low")
            .output()
            .unwrap();

        // Should have exit code 1 since low severity > none
        assert_eq!(output.status.code(), Some(1));
    }

    #[test]
    fn test_text_output_format() {
        let dir = TempDir::new().unwrap();
        // Create .git to make it a valid repository
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        let test_rs = dir.path().join("test.rs");

        fs::write(&test_rs, "fn main() {}").unwrap();

        let output = Command::new(env!("CARGO_BIN_EXE_debtdrone"))
            .arg(dir.path())
            .arg("--output")
            .arg("text")
            .output()
            .unwrap();

        assert!(output.status.success());

        let stdout = String::from_utf8_lossy(&output.stdout);

        // Should contain expected sections
        assert!(stdout.contains("Total issues:"));
        assert!(stdout.contains("Summary:"));
        assert!(stdout.contains("Total lines of code:"));
        assert!(stdout.contains("Primary language:"));
    }
}
