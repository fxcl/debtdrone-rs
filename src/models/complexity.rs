use serde::Serialize;
use uuid::Uuid;

/// ComplexityMetric - matches Go struct field names for JSON parity
/// Source: internal/models/complexity.go
#[derive(Debug, Clone, Serialize)]
pub struct ComplexityMetric {
    pub id: Uuid,
    pub file_path: String,
    pub function_name: String,
    pub start_line: i32,
    pub end_line: i32,
    pub cyclomatic_complexity: i32,
    pub cognitive_complexity: Option<i32>,
    pub nesting_depth: i32,
    pub parameter_count: i32,
    pub lines_of_code: i32,
    pub severity: String,
    pub technical_debt_minutes: i32,
    pub language: String,
}

/// ComplexityThresholds - default thresholds for severity classification
/// Source: internal/models/complexity.go:109-122
#[derive(Debug, Clone)]
pub struct ComplexityThresholds {
    pub cyclomatic_high: i32,
    pub cyclomatic_critical: i32,
    pub cognitive_high: i32,
    pub cognitive_critical: i32,
    pub nesting_warning: i32,
    pub nesting_critical: i32,
    pub parameter_warning: i32,
    pub parameter_critical: i32,
    pub lines_of_code_warning: i32,
    pub lines_of_code_critical: i32,
}

impl Default for ComplexityThresholds {
    fn default() -> Self {
        Self {
            cyclomatic_high: 10,
            cyclomatic_critical: 20,
            cognitive_high: 15,
            cognitive_critical: 25,
            nesting_warning: 4,
            nesting_critical: 6,
            parameter_warning: 5,
            parameter_critical: 7,
            lines_of_code_warning: 150,
            lines_of_code_critical: 300,
        }
    }
}
