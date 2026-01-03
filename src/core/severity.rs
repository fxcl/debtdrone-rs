// Severity classification logic
//
// This module implements the severity determination algorithm
// ported from the Go version.

use crate::models::complexity::ComplexityThresholds;

/// Port of internal/models/complexity.go:124-146
///
/// Determines the severity level based on complexity metrics.
/// Returns "critical", "high", "medium", or "low".
pub fn determine_severity(
    cyclomatic: i32,
    cognitive: i32,
    nesting: i32,
    params: i32,
    thresholds: &ComplexityThresholds,
) -> String {
    // Critical: cyclomatic > critical OR nesting > critical+1 OR cognitive > critical
    if cyclomatic > thresholds.cyclomatic_critical
        || nesting > thresholds.nesting_critical + 1
        || cognitive > thresholds.cognitive_critical
    {
        return "critical".to_string();
    }

    // High
    if cyclomatic > thresholds.cyclomatic_high
        || nesting > thresholds.nesting_warning + 1
        || params > thresholds.parameter_critical
        || cognitive > thresholds.cognitive_high
    {
        return "high".to_string();
    }

    // Medium
    if cyclomatic > thresholds.cyclomatic_high / 2
        || nesting > thresholds.nesting_warning
        || params > thresholds.parameter_warning
        || cognitive > thresholds.cognitive_high / 2
    {
        return "medium".to_string();
    }

    "low".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_severity_critical_high_cyclomatic() {
        let thresholds = ComplexityThresholds::default();
        let severity = determine_severity(25, 0, 0, 0, &thresholds);
        assert_eq!(severity, "critical");
    }

    #[test]
    fn test_severity_critical_nesting() {
        let thresholds = ComplexityThresholds::default();
        // nesting_critical+1 = 7, need > 7 for critical
        let severity = determine_severity(1, 0, 8, 0, &thresholds);
        assert_eq!(severity, "critical");
    }

    #[test]
    fn test_severity_critical_cognitive() {
        let thresholds = ComplexityThresholds::default();
        // cognitive_critical = 25
        let severity = determine_severity(1, 30, 0, 0, &thresholds);
        assert_eq!(severity, "critical");
    }

    #[test]
    fn test_severity_high_nesting() {
        let thresholds = ComplexityThresholds::default();
        // nesting_warning+1 = 5, need > 5 for high
        let severity = determine_severity(5, 0, 6, 0, &thresholds);
        assert_eq!(severity, "high");
    }

    #[test]
    fn test_severity_high_cyclomatic() {
        let thresholds = ComplexityThresholds::default();
        // cyclomatic_high = 10, need > 10
        let severity = determine_severity(15, 0, 0, 0, &thresholds);
        assert_eq!(severity, "high");
    }

    #[test]
    fn test_severity_high_params() {
        let thresholds = ComplexityThresholds::default();
        // parameter_critical = 7, need > 7
        let severity = determine_severity(1, 0, 0, 8, &thresholds);
        assert_eq!(severity, "high");
    }

    #[test]
    fn test_severity_high_cognitive() {
        let thresholds = ComplexityThresholds::default();
        // cognitive_high = 15, need > 15
        let severity = determine_severity(1, 20, 0, 0, &thresholds);
        assert_eq!(severity, "high");
    }

    #[test]
    fn test_severity_medium() {
        let thresholds = ComplexityThresholds::default();
        // cyclomatic_high/2 = 5, need > 5
        let severity = determine_severity(8, 0, 0, 0, &thresholds);
        assert_eq!(severity, "medium");
    }

    #[test]
    fn test_severity_medium_nesting() {
        let thresholds = ComplexityThresholds::default();
        // nesting_warning = 4, need > 4 for medium
        // nesting=5: 5 > 7 (no), 5 > 5 (no), 5 > 4 (yes) → medium
        let severity = determine_severity(1, 0, 5, 0, &thresholds);
        assert_eq!(severity, "medium");
    }

    #[test]
    fn test_severity_high_nesting_boundary() {
        let thresholds = ComplexityThresholds::default();
        // nesting=6: 6 > 7 (no), 6 > 5 (yes) → high
        let severity = determine_severity(1, 0, 6, 0, &thresholds);
        assert_eq!(severity, "high");
    }

    #[test]
    fn test_severity_medium_params() {
        let thresholds = ComplexityThresholds::default();
        // parameter_warning = 5, need > 5
        let severity = determine_severity(1, 0, 0, 6, &thresholds);
        assert_eq!(severity, "medium");
    }

    #[test]
    fn test_severity_low() {
        let thresholds = ComplexityThresholds::default();
        let severity = determine_severity(1, 0, 0, 0, &thresholds);
        assert_eq!(severity, "low");
    }

    #[test]
    fn test_severity_boundary_low_medium() {
        let thresholds = ComplexityThresholds::default();
        // At cyclomatic_high/2 = 5
        let severity = determine_severity(5, 0, 0, 0, &thresholds);
        assert_eq!(severity, "low");
    }

    #[test]
    fn test_severity_boundary_medium_high() {
        let thresholds = ComplexityThresholds::default();
        // At cyclomatic_high = 10
        let severity = determine_severity(10, 0, 0, 0, &thresholds);
        assert_eq!(severity, "medium");
    }

    #[test]
    fn test_severity_boundary_high_critical() {
        let thresholds = ComplexityThresholds::default();
        // At cyclomatic_critical = 20
        let severity = determine_severity(20, 0, 0, 0, &thresholds);
        assert_eq!(severity, "high");
    }
}
