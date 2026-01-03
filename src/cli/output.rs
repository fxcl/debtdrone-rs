use crate::cli::args::SeverityThreshold;
use crate::models::issue::TechnicalDebtIssue;
use console::Style;
use miette::{IntoDiagnostic, Result};

pub fn format_text(issues: &[TechnicalDebtIssue]) -> String {
    let mut output = String::new();

    output.push_str(&format!("Total issues: {}\n", issues.len()));

    for issue in issues {
        let severity_style = match issue.severity.as_str() {
            "critical" => Style::new().red().bold(),
            "high" => Style::new().red(),
            "medium" => Style::new().yellow(),
            "low" => Style::new().blue(),
            _ => Style::new(),
        };

        let line = issue.line_number.map_or_else(String::new, |l| format!(":{}", l));
        output.push_str(&format!(
            "[{}] {}{}: {}\n",
            severity_style.apply_to(&issue.severity),
            issue.file_path,
            line,
            issue.message
        ));
    }

    output
}

pub fn format_json(issues: &[TechnicalDebtIssue]) -> Result<String> {
    serde_json::to_string_pretty(issues).into_diagnostic()
}

pub fn get_exit_code(max_severity: &SeverityThreshold, fail_on: &SeverityThreshold) -> i32 {
    if max_severity > fail_on { 1 } else { 0 }
}
