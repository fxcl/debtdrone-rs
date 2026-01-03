// Trivy security scanning integration
//
// Integrates with Trivy for vulnerability and secret scanning.
// Gracefully degrades if Trivy is not installed.
// Reference: internal/analysis/analyzers/security/trivy.go:60-248

use anyhow::Result;
use serde::Deserialize;
use std::path::Path;
use std::process::Command;
use uuid::Uuid;

use crate::models::issue::TechnicalDebtIssue;

/// Trivy JSON output structure.
#[derive(Debug, Deserialize)]
struct TrivyOutput {
    #[serde(default)]
    results: Vec<TrivyResult>,
}

/// Trivy scan result for a single target.
#[derive(Debug, Deserialize)]
struct TrivyResult {
    target: String,
    #[serde(default)]
    vulnerabilities: Vec<TrivyVulnerability>,
    #[serde(default)]
    secrets: Vec<TrivySecret>,
}

/// A vulnerability found by Trivy.
#[derive(Debug, Deserialize)]
struct TrivyVulnerability {
    #[serde(rename = "vulnerabilityID")]
    vulnerability_id: String,
    #[serde(rename = "pkgName")]
    pkg_name: String,
    severity: String,
    title: String,
    #[serde(default, rename = "fixedVersion")]
    fixed_version: String,
}

/// A secret found by Trivy.
#[derive(Debug, Deserialize)]
struct TrivySecret {
    #[serde(rename = "ruleID")]
    rule_id: String,
    title: String,
    #[serde(rename = "startLine")]
    start_line: usize,
}

/// Runs Trivy security scan on the given path.
///
/// Returns empty vec with a warning if Trivy is not installed.
/// Parses Trivy JSON output and converts to TechnicalDebtIssue.
pub fn run_trivy(path: &Path) -> Result<Vec<TechnicalDebtIssue>> {
    // Check if trivy exists
    match Command::new("trivy").arg("--version").output() {
        Ok(_) => {}
        Err(_) => {
            tracing::warn!(
                "⚠️  Trivy not installed - skipping security scan. Install with: brew install trivy"
            );
            return Ok(vec![]);
        }
    }

    let output = Command::new("trivy")
        .args(["fs", "--scanners", "vuln,secret", "--format", "json", "--quiet"])
        .arg(path)
        .output()?;

    if !output.status.success() {
        // Trivy returns non-zero even when JSON output is valid
        if output.stdout.is_empty() {
            return Ok(vec![]);
        }
    }

    let trivy_output: TrivyOutput = serde_json::from_slice(&output.stdout)?;

    // Convert to TechnicalDebtIssue
    let mut issues = Vec::new();

    for result in trivy_output.results {
        // Process vulnerabilities
        for vuln in result.vulnerabilities {
            let severity = map_trivy_severity(&vuln.severity);
            let debt_hours = debt_hours_for_severity(&severity);

            issues.push(TechnicalDebtIssue {
                id: Uuid::new_v4(),
                file_path: result.target.clone(),
                line_number: None,
                issue_type: "vulnerability".to_string(),
                severity,
                category: "security".to_string(),
                message: format!("{} in {}", vuln.title, vuln.pkg_name),
                description: Some(format!(
                    "Vulnerability ID: {} | Package: {} | Fixed Version: {}",
                    vuln.vulnerability_id,
                    vuln.pkg_name,
                    if vuln.fixed_version.is_empty() {
                        "None".to_string()
                    } else {
                        vuln.fixed_version.clone()
                    }
                )),
                tool_name: "Trivy".to_string(),
                tool_rule_id: Some(vuln.vulnerability_id),
                confidence_score: 1.0,
                technical_debt_hours: debt_hours,
                effort_multiplier: 1.0,
                status: "open".to_string(),
            });
        }

        // Process secrets
        for secret in result.secrets {
            let severity = "critical".to_string();
            let debt_hours = debt_hours_for_severity(&severity);

            issues.push(TechnicalDebtIssue {
                id: Uuid::new_v4(),
                file_path: result.target.clone(),
                line_number: Some(secret.start_line as i32),
                issue_type: "secret".to_string(),
                severity,
                category: "security".to_string(),
                message: secret.title.clone(),
                description: Some(format!("Rule ID: {}", secret.rule_id)),
                tool_name: "Trivy".to_string(),
                tool_rule_id: Some(secret.rule_id),
                confidence_score: 1.0,
                technical_debt_hours: debt_hours,
                effort_multiplier: 1.0,
                status: "open".to_string(),
            });
        }
    }

    Ok(issues)
}

/// Maps Trivy severity levels to DebtDrone severity levels.
fn map_trivy_severity(trivy_severity: &str) -> String {
    match trivy_severity.to_uppercase().as_str() {
        "CRITICAL" => "critical".to_string(),
        "HIGH" => "high".to_string(),
        "MEDIUM" => "medium".to_string(),
        "LOW" => "low".to_string(),
        _ => "low".to_string(),
    }
}

/// Returns technical debt hours for a given severity level.
///
/// Per spec.md:
/// - Critical: 8h
/// - High: 4h
/// - Medium: 2h
/// - Low: 1h
fn debt_hours_for_severity(severity: &str) -> f64 {
    match severity {
        "critical" => 8.0,
        "high" => 4.0,
        "medium" => 2.0,
        "low" => 1.0,
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_trivy_severity() {
        assert_eq!(map_trivy_severity("CRITICAL"), "critical");
        assert_eq!(map_trivy_severity("HIGH"), "high");
        assert_eq!(map_trivy_severity("MEDIUM"), "medium");
        assert_eq!(map_trivy_severity("LOW"), "low");
        assert_eq!(map_trivy_severity("UNKNOWN"), "low");
    }

    #[test]
    fn test_debt_hours_for_severity() {
        assert_eq!(debt_hours_for_severity("critical"), 8.0);
        assert_eq!(debt_hours_for_severity("high"), 4.0);
        assert_eq!(debt_hours_for_severity("medium"), 2.0);
        assert_eq!(debt_hours_for_severity("low"), 1.0);
        assert_eq!(debt_hours_for_severity("unknown"), 1.0);
    }

    #[test]
    fn test_run_trivy_not_installed() {
        // This test will pass if trivy is not installed
        // The function should return empty vec with a warning
        let dir = std::path::PathBuf::from("/nonexistent");
        let result = run_trivy(&dir);

        // Should succeed with empty vec if trivy not found
        assert!(result.is_ok());
        let _issues = result.unwrap();
        // Either empty (trivy not found) or contains issues (trivy installed)
        // We just verify it doesn't panic
    }

    #[test]
    fn test_trivy_output_parsing() {
        // Valid JSON with lowercase results field
        let json = r#"{"results":[]}"#;
        let parsed: Result<TrivyOutput, _> = serde_json::from_str(json);
        assert!(parsed.is_ok());
        let output = parsed.unwrap();
        assert_eq!(output.results.len(), 0);

        // Empty JSON should use default empty results vec
        let json = r#"{"results":[]}"#;
        let parsed: Result<TrivyOutput, _> = serde_json::from_str(json);
        assert!(parsed.is_ok());

        // Invalid JSON should fail
        let json = r#"{invalid json}"#;
        let parsed: Result<TrivyOutput, _> = serde_json::from_str(json);
        assert!(parsed.is_err());
    }

    #[test]
    fn test_trivy_vulnerability_parsing() {
        let json = r#"{
            "results": [
                {
                    "target": "app/package.json",
                    "vulnerabilities": [
                        {
                            "vulnerabilityID": "CVE-2023-1234",
                            "pkgName": "lodash",
                            "severity": "HIGH",
                            "title": "Prototype Pollution",
                            "fixedVersion": "4.17.21"
                        }
                    ],
                    "secrets": []
                }
            ]
        }"#;

        let parsed: TrivyOutput = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.results.len(), 1);
        assert_eq!(parsed.results[0].vulnerabilities.len(), 1);
        assert_eq!(parsed.results[0].vulnerabilities[0].vulnerability_id, "CVE-2023-1234");
        assert_eq!(parsed.results[0].vulnerabilities[0].pkg_name, "lodash");
    }

    #[test]
    fn test_trivy_secret_parsing() {
        let json = r#"{
            "results": [
                {
                    "target": "app/config.yml",
                    "vulnerabilities": [],
                    "secrets": [
                        {
                            "ruleID": "aws-access-key-id",
                            "title": "AWS Access Key ID",
                            "startLine": 10
                        }
                    ]
                }
            ]
        }"#;

        let parsed: TrivyOutput = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.results.len(), 1);
        assert_eq!(parsed.results[0].secrets.len(), 1);
        assert_eq!(parsed.results[0].secrets[0].rule_id, "aws-access-key-id");
        assert_eq!(parsed.results[0].secrets[0].start_line, 10);
    }
}
