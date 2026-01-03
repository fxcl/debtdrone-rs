// JavaScript language analyzer
//
// Analyzes JavaScript code for complexity metrics using tree-sitter-javascript.
// Reference: javascript_analyzer.go

use anyhow::Result;
use tree_sitter::{Parser, Query, QueryCursor};
use uuid::Uuid;

use crate::analyzers::common::{calculate_loc, for_each_descendant, node_text};
use crate::core::analyzer::LanguageAnalyzer;
use crate::models::complexity::{ComplexityMetric, ComplexityThresholds};

/// JavaScript language analyzer using tree-sitter-javascript
pub struct JavaScriptAnalyzer {
    thresholds: ComplexityThresholds,
    function_query: Query,
}

impl JavaScriptAnalyzer {
    /// Create a new JavaScript analyzer
    pub fn new(thresholds: ComplexityThresholds) -> Result<Self> {
        let language = &tree_sitter_javascript::LANGUAGE.into();

        // Query for 4 function types
        let function_query = Query::new(
            language,
            r#"
(function_declaration
  name: (identifier) @name
  parameters: (formal_parameters) @params
  body: (_) @body
)

(variable_declarator
  name: (identifier) @name
  value: (arrow_function
    parameters: (formal_parameters) @params
    body: (_) @body
  )
)

(assignment_expression
  left: (member_expression
    property: (property_identifier) @name
  )
  right: (arrow_function
    parameters: (formal_parameters) @params
    body: (_) @body
  )
)

(function_expression
  name: (identifier)? @name
  parameters: (formal_parameters) @params
  body: (_) @body
)
"#,
        )?;

        Ok(Self {
            thresholds,
            function_query,
        })
    }

    /// Extract function name, handling arrow functions specially
    /// Reference: javascript_analyzer.go:167-208
    #[allow(dead_code)]
    fn extract_function_name(&self, node: &tree_sitter::Node, source: &[u8]) -> String {
        // For regular function declarations and expressions
        if node.kind() == "function_declaration" || node.kind() == "function_expression" {
            if let Some(name_node) = node.child_by_field_name("name") {
                return node_text(&name_node, source);
            }
        }

        // For variable_declarator (arrow functions assigned to variables)
        if node.kind() == "variable_declarator" {
            if let Some(name_node) = node.child_by_field_name("name") {
                return node_text(&name_node, source);
            }
        }

        // For assignment_expression (method shorthand: obj.method = () => {})
        if node.kind() == "assignment_expression" {
            if let Some(left) = node.child_by_field_name("left") {
                if left.kind() == "member_expression" {
                    if let Some(prop) = left.child_by_field_name("property") {
                        return node_text(&prop, source);
                    }
                }
            }
        }

        "anonymous".to_string()
    }

    /// Calculate cyclomatic complexity for a function node
    /// Reference: javascript_analyzer.go:247-270
    fn calculate_cyclomatic(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 1;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "for_statement" | "for_in_statement" |
                "for_of_statement" | "while_statement" | "do_statement" |
                "switch_case" | "catch_clause" => {
                    complexity += 1;
                }
                "ternary_expression" => {
                    complexity += 1;
                }
                "binary_expression" => {
                    let text = node_text(node, source);
                    if text.contains("&&") || text.contains("||") || text.contains("??") {
                        complexity += 1;
                    }
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate cognitive complexity for a function node
    /// Reference: javascript_analyzer.go:291-316
    fn calculate_cognitive(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 0;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "for_statement" | "for_in_statement" |
                "for_of_statement" | "while_statement" | "do_statement" |
                "switch_case" | "catch_clause" => {
                    complexity += 2;
                }
                "ternary_expression" => {
                    complexity += 1;
                }
                "binary_expression" => {
                    let text = node_text(node, source);
                    if text.contains("&&") || text.contains("||") || text.contains("??") {
                        complexity += 1;
                    }
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate maximum nesting depth for a function node
    /// Reference: javascript_analyzer.go:318-343
    fn calculate_nesting(&self, func_node: &tree_sitter::Node) -> i32 {
        let mut max_depth = 0;

        fn visit(node: &tree_sitter::Node, depth: i32, max_depth: &mut i32) {
            *max_depth = (*max_depth).max(depth);

            let is_nesting = matches!(
                node.kind(),
                "if_statement" | "for_statement" | "for_in_statement" |
                "for_of_statement" | "while_statement" | "do_statement" |
                "switch_statement" | "catch_clause"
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
    /// Reference: javascript_analyzer.go:272-288
    fn count_parameters(&self, params_node: Option<&tree_sitter::Node>, _source: &[u8]) -> i32 {
        let params = match params_node {
            Some(p) => p,
            None => return 0,
        };

        let mut count = 0;
        let mut cursor = params.walk();

        for child in params.children(&mut cursor) {
            match child.kind() {
                "identifier" | "rest_parameter" | "assignment_pattern" |
                "object_pattern" | "array_pattern" => {
                    count += 1;
                }
                _ => {}
            }
        }

        count
    }
}

impl LanguageAnalyzer for JavaScriptAnalyzer {
    fn language(&self) -> &str {
        "JavaScript"
    }

    fn extensions(&self) -> &[&str] {
        &["js", "jsx"]
    }

    fn analyze_file(
        &self,
        path: &std::path::Path,
        content: &[u8],
    ) -> Result<Vec<ComplexityMetric>> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_javascript::LANGUAGE.into())?;

        let tree = parser.parse(content, None).ok_or_else(|| anyhow::anyhow!("Failed to parse file"))?;

        let mut metrics = Vec::new();
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&self.function_query, tree.root_node(), content);

        for m in matches {
            // The query captures are: @name (index 0), @params (index 1), @body (index 2)
            // Since there's no @function capture, we need to get the function node from the name's parent
            let name_node = m.captures.first().map(|c| c.node);

            if let Some(name_node) = name_node {
                // Get the function name from the name capture
                let func_name = node_text(&name_node, content);

                // Find the actual function node (parent of name)
                // For function_declaration and function_expression, the parent is the function
                // For variable_declarator, we need to go up to get the variable_declarator
                // For assignment_expression, we need to go up to get the assignment
                let func_node = name_node.parent().and_then(|parent| {
                    match parent.kind() {
                        "function_declaration" | "function_expression" => Some(parent),
                        "variable_declarator" => Some(parent),
                        "property_identifier" => parent.parent().and_then(|p| {
                            if p.kind() == "member_expression" {
                                p.parent()
                            } else {
                                None
                            }
                        }),
                        _ => None,
                    }
                });

                if let Some(node) = func_node {
                    // Find params and body captures by iterating through captures
                    let params_node = m.captures.iter().find_map(|c| {
                        let node = c.node;
                        if node.kind() == "formal_parameters" {
                            Some(node)
                        } else {
                            None
                        }
                    });

                    let body_node = m.captures.iter().find_map(|c| {
                        let node = c.node;
                        let kind = node.kind();
                        if kind == "statement_block" || kind == "expression_statement" {
                            Some(node)
                        } else {
                            None
                        }
                    });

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
                            language: "JavaScript".to_string(),
                        });
                    }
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
    fn test_javascript_analyzer_simple() {
        let code = r#"
function simple() {
    return 1;
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = JavaScriptAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.js");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "simple");
        assert_eq!(metric.cyclomatic_complexity, 1);
    }

    #[test]
    fn test_javascript_arrow_function() {
        let code = r#"
const add = (a, b) => {
    return a + b;
};
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = JavaScriptAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.js");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "add");
        assert_eq!(metric.parameter_count, 2);
    }
}
