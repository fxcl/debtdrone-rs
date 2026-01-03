// Technical debt calculation metrics
//
// This module implements the tiered technical debt calculation algorithm
// ported from the Go version.

/// Port of internal/models/complexity.go:148-184
///
/// Calculates technical debt in minutes based on complexity metrics.
/// Uses a tiered formula to avoid over-penalizing moderately complex code.
pub fn calculate_technical_debt(
    cyclomatic: i32,
    cognitive: i32,
    nesting: i32,
    params: i32,
    loc: i32,
) -> i32 {
    let mut debt_minutes = 0;

    // Cyclomatic complexity tiers
    if cyclomatic > 20 {
        debt_minutes += (cyclomatic - 20) * 15;
    } else if cyclomatic > 10 {
        debt_minutes += (cyclomatic - 10) * 10;
    } else if cyclomatic > 5 {
        debt_minutes += (cyclomatic - 5) * 5;
    }

    // Cognitive complexity (single tier)
    if cognitive > 15 {
        debt_minutes += (cognitive - 15) * 8;
    }

    // Nesting depth tiers
    if nesting > 5 {
        debt_minutes += (nesting - 5) * 20;
    } else if nesting > 3 {
        debt_minutes += (nesting - 3) * 10;
    }

    // Parameter count tiers
    if params > 7 {
        debt_minutes += (params - 7) * 15;
    } else if params > 5 {
        debt_minutes += (params - 5) * 10;
    }

    // Lines of code tiers (divisible by 50)
    if loc > 300 {
        debt_minutes += ((loc - 300) / 50) * 30;
    } else if loc > 150 {
        debt_minutes += ((loc - 150) / 50) * 15;
    }

    debt_minutes.max(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_debt_calculation_simple() {
        // simple.go from testdata: cyclomatic=1, cognitive=0, nesting=0, params=0, loc=4
        let debt = calculate_technical_debt(1, 0, 0, 0, 4);
        assert_eq!(debt, 0);
    }

    #[test]
    fn test_debt_calculation_high_cyclomatic() {
        // cyclomatic=25 -> (25-20)*15 = 75 minutes
        let debt = calculate_technical_debt(25, 0, 0, 0, 10);
        assert_eq!(debt, 75);
    }

    #[test]
    fn test_debt_calculation_combined() {
        // cyc=15, cog=20, nest=4, params=6, loc=200
        // cyc: (15-10)*10 = 50
        // cog: (20-15)*8 = 40
        // nest: (4-3)*10 = 10
        // params: (6-5)*10 = 10
        // loc: ((200-150)/50)*15 = 15
        // total: 125 minutes
        let debt = calculate_technical_debt(15, 20, 4, 6, 200);
        assert_eq!(debt, 125);
    }

    #[test]
    fn test_debt_calculation_cognitive_only() {
        // cognitive=25 -> (25-15)*8 = 80 minutes
        let debt = calculate_technical_debt(1, 25, 0, 0, 10);
        assert_eq!(debt, 80);
    }

    #[test]
    fn test_debt_calculation_nesting_critical() {
        // nesting=7 -> (7-5)*20 = 40 minutes
        let debt = calculate_technical_debt(1, 0, 7, 0, 10);
        assert_eq!(debt, 40);
    }

    #[test]
    fn test_debt_calculation_params_high() {
        // params=8 -> (8-7)*15 = 15 minutes
        let debt = calculate_technical_debt(1, 0, 0, 8, 10);
        assert_eq!(debt, 15);
    }

    #[test]
    fn test_debt_calculation_loc_critical() {
        // loc=400 -> ((400-300)/50)*30 = 2*30 = 60 minutes
        let debt = calculate_technical_debt(1, 0, 0, 0, 400);
        assert_eq!(debt, 60);
    }

    #[test]
    fn test_debt_calculation_cyclomatic_thresholds() {
        // Test cyclomatic tier boundaries (tiers are mutually exclusive, not cumulative)
        assert_eq!(calculate_technical_debt(5, 0, 0, 0, 10), 0); // at threshold (5 > 5 is false)
        assert_eq!(calculate_technical_debt(6, 0, 0, 0, 10), 5); // just over (6-5)*5
        assert_eq!(calculate_technical_debt(10, 0, 0, 0, 10), 25); // at next threshold (10-5)*5
        assert_eq!(calculate_technical_debt(11, 0, 0, 0, 10), 10); // just over (11-10)*10
        assert_eq!(calculate_technical_debt(20, 0, 0, 0, 10), 100); // at critical (20-10)*10
        assert_eq!(calculate_technical_debt(21, 0, 0, 0, 10), 15); // just over critical (21-20)*15
    }
}
