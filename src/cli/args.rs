use clap::{Parser, ValueEnum};
use serde::Serialize;

#[derive(Debug, Clone, Parser)]
#[command(version, about, long_about = None)]
pub struct Args {
    pub path: String,

    #[arg(long, default_value = "high")]
    pub fail_on: SeverityThreshold,

    #[arg(short, long, default_value = "text")]
    pub output: OutputFormat,

    /// Number of parallel jobs for file processing (default: num_cpus)
    #[arg(long, default_value = "0")]
    pub jobs: usize,
}

#[derive(Debug, Clone, ValueEnum, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeverityThreshold {
    None,
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, ValueEnum)]
pub enum OutputFormat {
    Text,
    Json,
}
