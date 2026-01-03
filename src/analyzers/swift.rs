// Swift language analyzer
//
// Analyzes Swift code for complexity metrics using tree-sitter-swift.
// Reference: swift_analyzer.go

use anyhow::Result;
use tree_sitter::{Parser, Query, QueryCursor};
use uuid::Uuid;

use crate::analyzers::common::{calculate_loc, for_each_descendant, node_text};
use crate::core::analyzer::LanguageAnalyzer;
use crate::models::complexity::{ComplexityMetric, ComplexityThresholds};

/// Swift language analyzer using tree-sitter-swift
pub struct SwiftAnalyzer {
    thresholds: ComplexityThresholds,
    function_query: Query,
}

impl SwiftAnalyzer {
    /// Create a new Swift analyzer
    pub fn new(thresholds: ComplexityThresholds) -> Result<Self> {
        // experimental-tree-sitter-swift uses language() function
        let language = tree_sitter_swift::language();

        let function_query = Query::new(
            &language,
            r#"
(function_declaration
  name: (simple_identifier) @name
  body: (_) @body
) @function

(init_declaration
  body: (_) @body
) @init

(deinit_declaration
  body: (_) @body
) @deinit
"#,
        )?;

        Ok(Self {
            thresholds,
            function_query,
        })
    }

    /// Calculate cyclomatic complexity for a function node
    /// Reference: swift_analyzer.go:212-264
    fn calculate_cyclomatic(&self, func_node: &tree_sitter::Node, _source: &[u8]) -> i32 {
        let mut complexity = 1;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" => {
                    complexity += 1;
                }
                "guard_statement" => {
                    complexity += 1;
                }
                "for_statement" | "while_statement" | "repeat_while_statement" => {
                    complexity += 1;
                }
                "switch_entry" => {
                    complexity += 1;
                }
                "catch_clause" => {
                    complexity += 1;
                }
                "conjunction_expression" | "disjunction_expression" |
                "ternary_expression" | "nil_coalescing_expression" => {
                    complexity += 1;
                }
                "optional_chaining_expression" => {
                    complexity += 1;
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate cognitive complexity for a function node
    /// Reference: swift_analyzer.go:267-281
    fn calculate_cognitive(&self, func_node: &tree_sitter::Node, _source: &[u8]) -> i32 {
        let mut complexity = 0;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "guard_statement" | "switch_statement" |
                "while_statement" | "repeat_while_statement" | "for_statement" |
                "do_statement" | "catch_clause" => {
                    complexity += 2;
                }
                "conjunction_expression" | "disjunction_expression" => {
                    complexity += 1;
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate maximum nesting depth for a function node
    /// Reference: swift_analyzer.go:283-308
    fn calculate_nesting(&self, func_node: &tree_sitter::Node) -> i32 {
        let mut max_depth = 0;

        fn visit(node: &tree_sitter::Node, depth: i32, max_depth: &mut i32) {
            *max_depth = (*max_depth).max(depth);

            let is_nesting = matches!(
                node.kind(),
                "if_statement" | "for_statement" | "while_statement" |
                "do_statement" | "catch_clause" | "switch_statement"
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
    /// Reference: swift_analyzer.go:177-210
    fn count_parameters(&self, func_node: &tree_sitter::Node, _source: &[u8]) -> i32 {
        let mut count = 0;

        // Search for parameter nodes in the function
        for_each_descendant(func_node, |node| {
            if node.kind() == "parameter" {
                count += 1;
            }
        });

        count
    }
}

impl LanguageAnalyzer for SwiftAnalyzer {
    fn language(&self) -> &str {
        "Swift"
    }

    fn extensions(&self) -> &[&str] {
        &["swift"]
    }

    fn analyze_file(
        &self,
        path: &std::path::Path,
        content: &[u8],
    ) -> Result<Vec<ComplexityMetric>> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_swift::language())?;

        let tree = parser.parse(content, None).ok_or_else(|| anyhow::anyhow!("Failed to parse file"))?;

        let mut metrics = Vec::new();
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&self.function_query, tree.root_node(), content);

        for m in matches {
            // The query captures vary by pattern
            // For function_declaration: @function (0), @name (1), @body (2)
            // For init_declaration: @init (0), @body (1)
            // For deinit_declaration: @deinit (0), @body (1)
            let func_node = m.captures.first().map(|c| c.node);

            if let Some(node) = func_node {
                // Try to get function name from captures
                let func_name = m.captures.iter().find(|c| {
                    let kind = c.node.kind();
                    kind == "simple_identifier"
                }).map(|c| node_text(&c.node, content))
                  .unwrap_or_else(|| {
                      // For init/deinit, use the node type as name
                      match node.kind() {
                          "init_declaration" => "init".to_string(),
                          "deinit_declaration" => "deinit".to_string(),
                          _ => "anonymous".to_string(),
                      }
                  });

                // Find body capture
                let body_node = m.captures.iter().find(|c| {
                    let kind = c.node.kind();
                    kind.contains("body") || kind == "block"
                }).map(|c| c.node);

                if body_node.is_some() {
                    let cyclomatic = self.calculate_cyclomatic(&node, content);
                    let cognitive = self.calculate_cognitive(&node, content);
                    let nesting = self.calculate_nesting(&node);
                    let params = self.count_parameters(&node, content);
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
                        language: "Swift".to_string(),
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
    fn test_swift_analyzer_simple() {
        let code = r#"
func simple() -> Int {
    return 1
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = SwiftAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.swift");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "simple");
        assert_eq!(metric.cyclomatic_complexity, 1);
    }

    #[test]
    fn test_swift_analyzer_guard_statement() {
        let code = r#"
func withGuard(x: Int?) -> Int {
    guard let value = x else {
        return 0
    }
    return value
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = SwiftAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.swift");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        // 1 (base) + 1 (guard_statement) = 2
        assert_eq!(metric.cyclomatic_complexity, 2);
        // guard_statement = 2 in cognitive
        assert_eq!(metric.cognitive_complexity, Some(2));
    }

    #[test]
    fn test_swift_analyzer_optional_chaining() {
        let code = r#"
func withOptionalChaining(obj: SomeType?) {
    let value = obj?.value
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = SwiftAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.swift");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        // 1 (base) + 1 (optional_chaining_expression) = 2
        assert_eq!(metric.cyclomatic_complexity, 2);
    }

    #[test]
    fn test_swift_analyzer_init() {
        let code = r#"
class MyClass {
    init(value: Int) {
        self.value = value
    }

    var value: Int
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = SwiftAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.swift");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "init");
    }
}
