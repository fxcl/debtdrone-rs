// Go language analyzer
//
// Analyzes Go code for complexity metrics using tree-sitter-go.
// This is a port of the Go analyzer from go_analyzer.go and go_helpers.go.

use anyhow::Result;
use tree_sitter::{Parser, Query, QueryCursor};
use uuid::Uuid;

use crate::analyzers::common::{calculate_loc, for_each_descendant, node_text};
use crate::core::analyzer::LanguageAnalyzer;
use crate::models::complexity::{ComplexityMetric, ComplexityThresholds};

/// Go language analyzer using tree-sitter-go
pub struct GoAnalyzer {
    thresholds: ComplexityThresholds,
    function_query: Query,
}

impl GoAnalyzer {
    /// Create a new Go analyzer
    pub fn new(thresholds: ComplexityThresholds) -> Result<Self> {
        let function_query = Query::new(
            &tree_sitter_go::LANGUAGE.into(),
            "(function_declaration name: (identifier) @name parameters: (parameter_list)? @params body: (block)? @body) @function",
        )?;

        Ok(Self {
            thresholds,
            function_query,
        })
    }

    /// Calculate cyclomatic complexity for a function node
    /// Reference: go_helpers.go:12-35
    fn calculate_cyclomatic(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 1;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "for_statement" | "for_range" |
                "case_clause" | "comm_clause" => {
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
    /// Reference: go_helpers.go:39-67
    fn calculate_cognitive(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 0;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" => {
                    complexity += 1;
                    // Check for else clause
                    if node.child_by_field_name("alternative").is_some() {
                        complexity += 1;
                    }
                }
                "for_statement" | "for_range" | "switch_statement" |
                "type_switch_statement" | "select_statement" => {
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

    /// Calculate maximum nesting depth for a function node
    /// Reference: go_helpers.go:71-152
    fn calculate_nesting(&self, func_node: &tree_sitter::Node) -> i32 {
        let mut max_depth = 0;

        fn visit(node: &tree_sitter::Node, depth: i32, max_depth: &mut i32) {
            *max_depth = (*max_depth).max(depth);

            // Check if this is a nesting node
            let is_nesting = matches!(
                node.kind(),
                "if_statement" | "for_statement" | "for_range" |
                "switch_statement" | "type_switch_statement" | "select_statement"
            );

            let new_depth = if is_nesting { depth + 1 } else { depth };

            // Recursively visit children
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                visit(&child, new_depth, max_depth);
            }
        }

        visit(func_node, 0, &mut max_depth);
        max_depth
    }

    /// Count parameters in a function declaration
    /// Reference: go_helpers.go:156-168
    fn count_parameters(&self, params_node: Option<&tree_sitter::Node>, _source: &[u8]) -> i32 {
        let params = match params_node {
            Some(p) => p,
            None => return 0,
        };

        let mut count = 0;
        let mut cursor = params.walk();

        for child in params.children(&mut cursor) {
            if child.kind() == "parameter_declaration" {
                // Count identifiers in this parameter declaration
                let mut child_cursor = child.walk();
                for subchild in child.children(&mut child_cursor) {
                    if subchild.kind() == "identifier" {
                        count += 1;
                    }
                }
                // If no identifiers found, count the parameter itself (unnamed parameter)
                if count == 0 {
                    count += 1;
                }
            }
        }

        count
    }
}

impl LanguageAnalyzer for GoAnalyzer {
    fn language(&self) -> &str {
        "Go"
    }

    fn extensions(&self) -> &[&str] {
        &["go"]
    }

    fn analyze_file(
        &self,
        path: &std::path::Path,
        content: &[u8],
    ) -> Result<Vec<ComplexityMetric>> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_go::LANGUAGE.into())?;

        let tree = parser.parse(content, None).ok_or_else(|| anyhow::anyhow!("Failed to parse file"))?;

        let mut metrics = Vec::new();
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&self.function_query, tree.root_node(), content);

        for m in matches {
            // The query captures are: @function (index 0), @name (index 1), @params (index 2), @body (index 3)
            // Get the function node (the entire function_declaration)
            let func_node = m.captures.first().map(|c| c.node);

            if let Some(node) = func_node {
                // Capture indices from query:
                // 0 = @function (the whole function_declaration node)
                // 1 = @name (the identifier)
                // 2 = @params (parameter_list)
                // 3 = @body (block)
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

                // Only analyze if we have a body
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
                        language: "Go".to_string(),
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
    fn test_go_analyzer_simple_function() {
        let code = r#"
package main

func simple() int {
    return 1
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = GoAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.go");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "simple");
        assert_eq!(metric.cyclomatic_complexity, 1);
        assert_eq!(metric.cognitive_complexity, Some(0));
        assert_eq!(metric.nesting_depth, 0);
        assert_eq!(metric.parameter_count, 0);
        assert_eq!(metric.technical_debt_minutes, 0);
    }

    #[test]
    fn test_go_analyzer_with_if() {
        let code = r#"
package main

func withIf(x int) int {
    if x > 0 {
        return 1
    }
    return 0
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = GoAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.go");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.cyclomatic_complexity, 2); // 1 (base) + 1 (if)
        assert_eq!(metric.cognitive_complexity, Some(1)); // 1 (if)
    }

    #[test]
    fn test_go_analyzer_with_parameters() {
        let code = r#"
package main

func withParams(a, b int, c string) int {
    return a + b
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = GoAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.go");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.parameter_count, 3);
    }
}
