use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// TechnicalDebtIssue - matches Go struct field names for JSON parity
/// Source: internal/models/database.go:143-173
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TechnicalDebtIssue {
    pub id: Uuid,
    pub file_path: String,
    pub line_number: Option<i32>,
    pub issue_type: String,     // "complexity"
    pub severity: String,       // "critical", "high", "medium", "low"
    pub category: String,       // "function_complexity"
    pub message: String,
    pub description: Option<String>,
    pub tool_name: String,
    pub tool_rule_id: Option<String>,
    pub confidence_score: f64,
    pub technical_debt_hours: f64,
    pub effort_multiplier: f64,
    pub status: String,         // "open"
}
