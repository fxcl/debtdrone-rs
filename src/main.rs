use anyhow::{Context, Result};
use rayon::prelude::*;
use std::path::Path;
use std::sync::Arc;

use debtdrone::cli::args::Args;
use debtdrone::cli::args::SeverityThreshold;
use debtdrone::cli::output::{format_text, get_exit_code};
use debtdrone::models::complexity::ComplexityMetric;
use debtdrone::models::complexity::ComplexityThresholds;
use debtdrone::models::issue::TechnicalDebtIssue;
use debtdrone::utils::progress::ConcurrentProgress;

use clap::Parser;
use uuid::Uuid;

fn main() -> Result<()> {
    let cli = Args::parse();

    // Determine number of parallel jobs
    let num_jobs = if cli.jobs == 0 {
        num_cpus::get()
    } else {
        cli.jobs
    };

    // Configure rayon thread pool
    if num_jobs == 1 {
        // Sequential processing for debugging
        rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build_global()
            .context("Failed to configure rayon thread pool")?;
    } else {
        rayon::ThreadPoolBuilder::new()
            .num_threads(num_jobs)
            .build_global()
            .context("Failed to configure rayon thread pool")?;
    }

    // Validate input path is a git repository
    let path = Path::new(&cli.path);
    if !path.join(".git").exists() {
        anyhow::bail!("Not a git repository: {}", cli.path);
    }

    // Collect all code files for analysis
    let files: Vec<_> = walkdir::WalkDir::new(path)
        .into_iter()
        .filter_entry(|e| {
            !e.path()
                .components()
                .any(|c| c.as_os_str() == ".git" || c.as_os_str() == "node_modules")
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| {
            e.path()
                .extension()
                .and_then(|ext| ext.to_str())
                .map(debtdrone::analyzers::factory::is_supported_extension)
                .unwrap_or(false)
        })
        .map(|e| e.path().to_path_buf())
        .collect();

    if files.is_empty() {
        eprintln!("No supported code files found in {}", cli.path);
        return Ok(());
    }

    // Create progress tracker
    let progress = Arc::new(ConcurrentProgress::new(files.len() as u64));
    progress.set_message("Analyzing files");

    // Create analyzer factory with default thresholds
    let thresholds = ComplexityThresholds::default();

    // Parallel file analysis using rayon
    let all_issues: Vec<TechnicalDebtIssue> = files
        .par_iter() // Parallel iterator
        .map(|file_path| {
            let result = analyze_file(file_path, &thresholds, &progress);

            // Handle parse errors gracefully - log warning and continue
            if let Err(ref e) = result {
                tracing::warn!("Failed to analyze {}: {}", file_path.display(), e);
            }

            result.unwrap_or_default()
        })
        .flatten()
        .collect();

    progress.finish();

    // Run line counter
    let (total_lines, file_count) = debtdrone::analyzers::line_counter::count_lines(path)
        .context("Failed to count lines of code")?;

    // Detect languages
    let lang_stats = debtdrone::utils::detection::detect_languages(path)
        .context("Failed to detect languages")?;

    // Run Trivy security scan (gracefully degrades if not installed)
    let trivy_issues = debtdrone::external::trivy::run_trivy(path).unwrap_or_default();

    // Combine all issues
    let mut combined_issues: Vec<TechnicalDebtIssue> = all_issues;
    combined_issues.extend(trivy_issues);

    // Sort by severity and file path
    combined_issues.sort_by(|a, b| {
        match (&a.severity, &b.severity) {
            (sa, sb) if sa == sb => a.file_path.cmp(&b.file_path),
            (sa, sb) => {
                let severity_order = |s: &str| -> u8 {
                    match s {
                        "critical" => 4,
                        "high" => 3,
                        "medium" => 2,
                        "low" => 1,
                        _ => 0,
                    }
                };
                severity_order(sb).cmp(&severity_order(sa))
            }
        }
    });

    // Determine max severity for exit code
    let max_severity = combined_issues
        .iter()
        .map(|i| &i.severity)
        .max_by_key(|s| match s.as_str() {
            "critical" => 4,
            "high" => 3,
            "medium" => 2,
            "low" => 1,
            _ => 0,
        })
        .and_then(|s| match s.as_str() {
            "critical" => Some(SeverityThreshold::Critical),
            "high" => Some(SeverityThreshold::High),
            "medium" => Some(SeverityThreshold::Medium),
            "low" => Some(SeverityThreshold::Low),
            _ => None,
        })
        .unwrap_or(SeverityThreshold::None);

    // Format output
    let output = match cli.output {
        debtdrone::cli::args::OutputFormat::Text => format_text(&combined_issues),
        debtdrone::cli::args::OutputFormat::Json => {
            serde_json::to_string_pretty(&combined_issues)
                .context("Failed to serialize JSON output")?
        }
    };

    println!("{}", output);

    // Print summary statistics
    if matches!(cli.output, debtdrone::cli::args::OutputFormat::Text) {
        println!();
        println!("Summary:");
        println!("  Total lines of code: {}", total_lines);
        println!("  Code files: {}", file_count);
        println!("  Primary language: {}", lang_stats.primary);
        println!("  Issues found: {}", combined_issues.len());
        println!("  Max severity: {:?}", max_severity);
    }

    // Exit with appropriate code
    let exit_code = get_exit_code(&max_severity, &cli.fail_on);
    std::process::exit(exit_code);
}

/// Analyzes a single file and returns complexity issues.
fn analyze_file(
    file_path: &Path,
    thresholds: &ComplexityThresholds,
    progress: &ConcurrentProgress,
) -> Result<Vec<TechnicalDebtIssue>> {
    // Read file content
    let content = std::fs::read(file_path)
        .with_context(|| format!("Failed to read file: {}", file_path.display()))?;

    // Get analyzer for this file type
    let analyzer = debtdrone::analyzers::factory::analyzer_for_path(file_path, thresholds)?;

    let analyzer = match analyzer {
        Some(a) => a,
        None => return Ok(vec![]),
    };

    // Analyze the file - returns ComplexityMetrics
    let metrics = analyzer
        .analyze_file(file_path, &content)
        .with_context(|| format!("Failed to analyze file: {}", file_path.display()))?;

    // Convert ComplexityMetrics to TechnicalDebtIssues
    let issues: Vec<TechnicalDebtIssue> = metrics
        .into_iter()
        .map(convert_metric_to_issue)
        .collect();

    progress.inc();

    Ok(issues)
}

/// Converts a ComplexityMetric to a TechnicalDebtIssue.
fn convert_metric_to_issue(metric: ComplexityMetric) -> TechnicalDebtIssue {
    TechnicalDebtIssue {
        id: Uuid::new_v4(),
        file_path: metric.file_path,
        line_number: Some(metric.start_line),
        issue_type: "complexity".to_string(),
        severity: metric.severity.clone(),
        category: "function_complexity".to_string(),
        message: format!(
            "Complex function: {} (cyclomatic: {}, cognitive: {:?}, nesting: {})",
            metric.function_name,
            metric.cyclomatic_complexity,
            metric.cognitive_complexity,
            metric.nesting_depth
        ),
        description: Some(format!(
            "Function '{}' has {} lines of code with cyclomatic complexity {}, nesting depth {}, and {} parameters",
            metric.function_name,
            metric.lines_of_code,
            metric.cyclomatic_complexity,
            metric.nesting_depth,
            metric.parameter_count
        )),
        tool_name: "debtdrone".to_string(),
        tool_rule_id: Some(format!("complexity-{}", metric.severity)),
        confidence_score: 1.0,
        technical_debt_hours: metric.technical_debt_minutes as f64 / 60.0,
        effort_multiplier: 1.0,
        status: "open".to_string(),
    }
}
