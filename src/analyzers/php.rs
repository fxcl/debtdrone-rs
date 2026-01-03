// PHP language analyzer
//
// Analyzes PHP code for complexity metrics using tree-sitter-php.
// Reference: php_analyzer.go

use anyhow::Result;
use tree_sitter::{Parser, Query, QueryCursor};
use uuid::Uuid;

use crate::analyzers::common::{calculate_loc, for_each_descendant, node_text};
use crate::core::analyzer::LanguageAnalyzer;
use crate::models::complexity::{ComplexityMetric, ComplexityThresholds};

/// PHP language analyzer using tree-sitter-php
pub struct PhpAnalyzer {
    thresholds: ComplexityThresholds,
    function_query: Query,
}

impl PhpAnalyzer {
    /// Create a new PHP analyzer
    pub fn new(thresholds: ComplexityThresholds) -> Result<Self> {
        let function_query = Query::new(
            &tree_sitter_php::LANGUAGE_PHP.into(),
            r#"
(function_definition
  name: (name) @name
  body: (compound_statement) @body
) @function

(method_declaration
  name: (name) @name
  body: (compound_statement) @body
) @function
"#,
        )?;

        Ok(Self {
            thresholds,
            function_query,
        })
    }

    /// Check if a binary_expression is a PHP boolean operator
    /// PHP has special logical operators: and, or, xor in addition to &&, ||
    fn is_boolean_operator(&self, node: &tree_sitter::Node, source: &[u8]) -> bool {
        if node.kind() == "binary_expression" {
            let text = node_text(node, source);
            // Check for all PHP boolean operators
            text.contains("&&") || text.contains("||") ||
            text.contains("and") || text.contains("or") || text.contains("xor")
        } else {
            false
        }
    }

    /// Calculate cyclomatic complexity for a function node
    /// Reference: php_analyzer.go:173-220
    fn calculate_cyclomatic(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 1;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "while_statement" | "do_statement" |
                "for_statement" | "foreach_statement" | "switch_statement" => {
                    complexity += 1;
                }
                "case_statement" | "default_statement" => {
                    complexity += 1;
                }
                "catch_clause" => {
                    complexity += 1;
                }
                "conditional_expression" | "null_coalescing_expression" => {
                    complexity += 1;
                }
                _ => {
                    // Check for boolean operators (including and, or, xor)
                    if self.is_boolean_operator(node, source) {
                        complexity += 1;
                    }
                }
            }
        });

        complexity
    }

    /// Calculate cognitive complexity for a function node
    /// Reference: php_analyzer.go:222-243
    fn calculate_cognitive(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 0;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "for_statement" | "foreach_statement" |
                "while_statement" | "do_statement" | "case_statement" |
                "catch_clause" | "else_if_clause" => {
                    complexity += 2;
                }
                _ => {
                    // Check for boolean operators
                    if self.is_boolean_operator(node, source) {
                        complexity += 1;
                    }
                }
            }
        });

        complexity
    }

    /// Calculate maximum nesting depth for a function node
    /// Reference: php_analyzer.go:245-270
    fn calculate_nesting(&self, func_node: &tree_sitter::Node) -> i32 {
        let mut max_depth = 0;

        fn visit(node: &tree_sitter::Node, depth: i32, max_depth: &mut i32) {
            *max_depth = (*max_depth).max(depth);

            let is_nesting = matches!(
                node.kind(),
                "if_statement" | "for_statement" | "foreach_statement" |
                "while_statement" | "do_statement" | "switch_statement" | "catch_clause"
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
    /// Reference: php_analyzer.go:155-170
    fn count_parameters(&self, params_node: Option<&tree_sitter::Node>, _source: &[u8]) -> i32 {
        let params = match params_node {
            Some(p) => p,
            None => return 0,
        };

        let mut count = 0;
        let mut cursor = params.walk();

        for child in params.children(&mut cursor) {
            match child.kind() {
                "simple_parameter" | "variadic_parameter" | "property_promotion_parameter" => {
                    count += 1;
                }
                _ => {}
            }
        }

        count
    }
}

impl LanguageAnalyzer for PhpAnalyzer {
    fn language(&self) -> &str {
        "PHP"
    }

    fn extensions(&self) -> &[&str] {
        &["php"]
    }

    fn analyze_file(
        &self,
        path: &std::path::Path,
        content: &[u8],
    ) -> Result<Vec<ComplexityMetric>> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_php::LANGUAGE_PHP.into())?;

        let tree = parser.parse(content, None).ok_or_else(|| anyhow::anyhow!("Failed to parse file"))?;

        let mut metrics = Vec::new();
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&self.function_query, tree.root_node(), content);

        for m in matches {
            // The query captures are: @function (index 0), @name (index 1), @body (index 2)
            let func_node = m.captures.first().map(|c| c.node);

            if let Some(node) = func_node {
                let name_idx = 1;
                let body_idx = 2;

                let func_name = if m.captures.len() > name_idx {
                    node_text(&m.captures[name_idx].node, content)
                } else {
                    "anonymous".to_string()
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
                    let params = self.count_parameters(node.child_by_field_name("parameters").as_ref(), content);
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
                        language: "PHP".to_string(),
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
    fn test_php_analyzer_simple() {
        let code = r#"
<?php
function simple() {
    return 1;
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = PhpAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.php");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "simple");
        assert_eq!(metric.cyclomatic_complexity, 1);
    }

    #[test]
    fn test_php_analyzer_boolean_operators() {
        // Test that 'and', 'or', 'xor' operators are counted
        let code = r#"
<?php
function withBooleanOperators($a, $b) {
    if ($a and $b) {
        return 1;
    }
    if ($a or $b) {
        return 2;
    }
    if ($a xor $b) {
        return 3;
    }
    return 0;
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = PhpAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.php");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        // 1 (base) + 3 (if statements) + 3 (and/or/xor) = 7
        assert_eq!(metric.cyclomatic_complexity, 7);
    }

    #[test]
    fn test_php_analyzer_with_foreach() {
        let code = r#"
<?php
function withForeach($items) {
    foreach ($items as $item) {
        echo $item;
    }
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = PhpAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.php");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.cyclomatic_complexity, 2); // 1 (base) + 1 (foreach)
    }
}
