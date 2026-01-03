// Rust language analyzer
//
// Analyzes Rust code for complexity metrics using tree-sitter-rust.
// This is meta-analysis - using Rust to analyze Rust code.
// Reference: rust_analyzer.go

use anyhow::Result;
use tree_sitter::{Parser, Query, QueryCursor};
use uuid::Uuid;

use crate::analyzers::common::{calculate_loc, for_each_descendant, node_text};
use crate::core::analyzer::LanguageAnalyzer;
use crate::models::complexity::{ComplexityMetric, ComplexityThresholds};

/// Rust language analyzer using tree-sitter-rust
pub struct RustAnalyzer {
    thresholds: ComplexityThresholds,
    function_query: Query,
}

impl RustAnalyzer {
    /// Create a new Rust analyzer
    pub fn new(thresholds: ComplexityThresholds) -> Result<Self> {
        let function_query = Query::new(
            &tree_sitter_rust::LANGUAGE.into(),
            "(function_item name: (identifier) @name parameters: (parameters)? @params body: (block) @body) @function",
        )?;

        Ok(Self {
            thresholds,
            function_query,
        })
    }

    /// Calculate cyclomatic complexity for a function node
    /// Reference: rust_analyzer.go:170-221
    fn calculate_cyclomatic(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 1;
        let mut match_arm_counted = false;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_expression" | "while_expression" | "for_expression" |
                "loop_expression" | "try_expression" => {
                    complexity += 1;
                    match_arm_counted = false;
                }
                "match_expression" => {
                    complexity += 1;
                    match_arm_counted = false; // Reset for new match
                }
                "match_arm" => {
                    // Only count the first match_arm within each match_expression
                    if !match_arm_counted {
                        complexity += 1;
                        match_arm_counted = true;
                    }
                }
                "or_pattern" => {
                    complexity += 1;
                }
                "binary_expression" => {
                    let text = node_text(node, source);
                    if text.contains("&&") || text.contains("||") {
                        complexity += 1;
                    }
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate cognitive complexity for a function node
    /// Reference: rust_analyzer.go:223-244
    fn calculate_cognitive(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 0;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_expression" | "match_expression" | "while_expression" |
                "for_expression" | "loop_expression" => {
                    complexity += 2;
                }
                "binary_expression" => {
                    let text = node_text(node, source);
                    if text.contains("&&") || text.contains("||") {
                        complexity += 1;
                    }
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate maximum nesting depth for a function node
    /// Reference: rust_analyzer.go:246-271
    fn calculate_nesting(&self, func_node: &tree_sitter::Node) -> i32 {
        let mut max_depth = 0;

        fn visit(node: &tree_sitter::Node, depth: i32, max_depth: &mut i32) {
            *max_depth = (*max_depth).max(depth);

            let is_nesting = matches!(
                node.kind(),
                "if_expression" | "match_expression" |
                "while_expression" | "for_expression" | "loop_expression"
            );

            let new_depth = if is_nesting { depth + 1 } else { depth };

            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                visit(&child, new_depth, max_depth);
            }
        }

        visit(func_node, 0, &mut max_depth);
        max_depth
    }

    /// Count parameters
    /// Reference: rust_analyzer.go:156-168
    fn count_parameters(&self, params_node: Option<&tree_sitter::Node>, _source: &[u8]) -> i32 {
        let params = match params_node {
            Some(p) => p,
            None => return 0,
        };

        let mut count = 0;
        let mut cursor = params.walk();

        for child in params.children(&mut cursor) {
            if child.kind() == "parameter" {
                count += 1;
            }
        }

        count
    }
}

impl LanguageAnalyzer for RustAnalyzer {
    fn language(&self) -> &str {
        "Rust"
    }

    fn extensions(&self) -> &[&str] {
        &["rs"]
    }

    fn analyze_file(
        &self,
        path: &std::path::Path,
        content: &[u8],
    ) -> Result<Vec<ComplexityMetric>> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_rust::LANGUAGE.into())?;

        let tree = parser.parse(content, None).ok_or_else(|| anyhow::anyhow!("Failed to parse file"))?;

        let mut metrics = Vec::new();
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&self.function_query, tree.root_node(), content);

        for m in matches {
            // The query captures are: @function (index 0), @name (index 1), @params (index 2), @body (index 3)
            let func_node = m.captures.first().map(|c| c.node);

            if let Some(node) = func_node {
                let name_idx = 1;
                let params_idx = 2;
                let body_idx = 3;

                let func_name = if m.captures.len() > name_idx {
                    node_text(&m.captures[name_idx].node, content)
                } else {
                    "anonymous".to_string()
                };

                let params_node = if m.captures.len() > params_idx {
                    Some(m.captures[params_idx].node)
                } else {
                    None
                };

                let body_node = if m.captures.len() > body_idx {
                    Some(m.captures[body_idx].node)
                } else {
                    None
                };

                if body_node.is_some() {
                    let cyclomatic = self.calculate_cyclomatic(&node, content);
                    let cognitive = self.calculate_cognitive(&node, content);
                    let nesting = self.calculate_nesting(&node);
                    let params = self.count_parameters(params_node.as_ref(), content);
                    let loc = calculate_loc(&node);

                    use crate::core::{metrics, severity};

                    let debt = metrics::calculate_technical_debt(
                        cyclomatic, cognitive, nesting, params, loc,
                    );

                    let severity = severity::determine_severity(
                        cyclomatic, cognitive, nesting, params, &self.thresholds,
                    );

                    let start_line = node.start_position().row + 1;
                    let end_line = node.end_position().row + 1;

                    metrics.push(ComplexityMetric {
                        id: Uuid::new_v4(),
                        file_path: path.display().to_string(),
                        function_name: func_name,
                        start_line: start_line as i32,
                        end_line: end_line as i32,
                        cyclomatic_complexity: cyclomatic,
                        cognitive_complexity: Some(cognitive),
                        nesting_depth: nesting,
                        parameter_count: params,
                        lines_of_code: loc,
                        severity,
                        technical_debt_minutes: debt,
                        language: "Rust".to_string(),
                    });
                }
            }
        }

        Ok(metrics)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rust_analyzer_simple() {
        let code = r#"
fn simple() -> i32 {
    1
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = RustAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.rs");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "simple");
        assert_eq!(metric.cyclomatic_complexity, 1);
        assert_eq!(metric.cognitive_complexity, Some(0));
        assert_eq!(metric.technical_debt_minutes, 0);
    }

    #[test]
    fn test_rust_analyzer_with_if() {
        let code = r#"
fn with_if(x: i32) -> i32 {
    if x > 0 {
        1
    } else {
        0
    }
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = RustAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.rs");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.cyclomatic_complexity, 2); // 1 (base) + 1 (if)
        assert_eq!(metric.cognitive_complexity, Some(2)); // if_expression = 2
    }

    #[test]
    fn test_rust_analyzer_with_match() {
        let code = r#"
fn with_match(x: i32) -> i32 {
    match x {
        1 => 10,
        2 => 20,
        _ => 0,
    }
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = RustAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.rs");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.cyclomatic_complexity, 3); // 1 (base) + 1 (match) + 1 (match_arm)
    }
}
