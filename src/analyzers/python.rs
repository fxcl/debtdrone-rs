// Python language analyzer
//
// Analyzes Python code for complexity metrics using tree-sitter-python.
// Reference: python_analyzer.go

use anyhow::Result;
use tree_sitter::{Parser, Query, QueryCursor};
use uuid::Uuid;

use crate::analyzers::common::{calculate_loc, for_each_descendant, node_text};
use crate::core::analyzer::LanguageAnalyzer;
use crate::models::complexity::{ComplexityMetric, ComplexityThresholds};

/// Python language analyzer using tree-sitter-python
pub struct PythonAnalyzer {
    thresholds: ComplexityThresholds,
    function_query: Query,
}

impl PythonAnalyzer {
    /// Create a new Python analyzer
    pub fn new(thresholds: ComplexityThresholds) -> Result<Self> {
        let function_query = Query::new(
            &tree_sitter_python::LANGUAGE.into(),
            "(function_definition name: (identifier) @name parameters: (parameters) @params body: (block) @body) @function",
        )?;

        Ok(Self {
            thresholds,
            function_query,
        })
    }

    /// Calculate cyclomatic complexity for a function node
    /// Reference: python_analyzer.go:129-145
    fn calculate_cyclomatic(&self, func_node: &tree_sitter::Node, _source: &[u8]) -> i32 {
        let mut complexity = 1; // Base complexity

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "elif_clause" | "for_statement" |
                "while_statement" | "except_clause" | "case_clause" |
                "conditional_expression" => {
                    complexity += 1;
                }
                "boolean_operator" => {
                    complexity += 1;
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate cognitive complexity for a function node
    /// Reference: python_analyzer.go:191-203
    fn calculate_cognitive(&self, func_node: &tree_sitter::Node, _source: &[u8]) -> i32 {
        let mut complexity = 0;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "for_statement" | "while_statement" |
                "try_statement" | "elif_clause" | "except_clause" => {
                    complexity += 2;
                }
                "boolean_operator" => {
                    complexity += 1;
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate maximum nesting depth for a function node
    /// Reference: python_analyzer.go:206-232
    fn calculate_nesting(&self, func_node: &tree_sitter::Node) -> i32 {
        let mut max_depth = 0;

        fn visit(node: &tree_sitter::Node, depth: i32, max_depth: &mut i32) {
            *max_depth = (*max_depth).max(depth);

            let is_nesting = matches!(
                node.kind(),
                "if_statement" | "for_statement" |
                "while_statement" | "match_statement" | "except_clause"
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

    /// Count parameters excluding "self" and "cls"
    /// Reference: python_analyzer.go:147-188
    fn count_parameters(&self, params_node: Option<&tree_sitter::Node>, source: &[u8]) -> i32 {
        let params = match params_node {
            Some(p) => p,
            None => return 0,
        };

        let mut count = 0;
        let mut cursor = params.walk();

        for child in params.children(&mut cursor) {
            match child.kind() {
                "identifier" => {
                    let name = node_text(&child, source);
                    if name != "self" && name != "cls" {
                        count += 1;
                    }
                }
                "typed_parameter" | "default_parameter" | "typed_default_parameter" => {
                    // Extract the identifier name
                    let mut child_cursor = child.walk();
                    for subchild in child.children(&mut child_cursor) {
                        if subchild.kind() == "identifier" {
                            let name = node_text(&subchild, source);
                            if name != "self" && name != "cls" {
                                count += 1;
                            }
                        }
                    }
                }
                "list_splat_pattern" | "dictionary_splat_pattern" => {
                    // *args and **kwargs style parameters
                    count += 1;
                }
                _ => {}
            }
        }

        count
    }
}

impl LanguageAnalyzer for PythonAnalyzer {
    fn language(&self) -> &str {
        "Python"
    }

    fn extensions(&self) -> &[&str] {
        &["py"]
    }

    fn analyze_file(
        &self,
        path: &std::path::Path,
        content: &[u8],
    ) -> Result<Vec<ComplexityMetric>> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_python::LANGUAGE.into())?;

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
                        language: "Python".to_string(),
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
    fn test_python_analyzer_simple() {
        let code = r#"
def simple():
    return 1
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = PythonAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.py");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "simple");
        assert_eq!(metric.cyclomatic_complexity, 1);
        assert_eq!(metric.cognitive_complexity, Some(0));
        assert_eq!(metric.technical_debt_minutes, 0);
    }

    #[test]
    fn test_python_analyzer_self_exclusion() {
        let code = r#"
class MyClass:
    def method_with_self(self, a, b):
        return a + b
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = PythonAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.py");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.parameter_count, 2); // self is excluded
    }

    #[test]
    fn test_python_analyzer_cls_exclusion() {
        let code = r#"
class MyClass:
    @classmethod
    def class_method(cls, a, b):
        return a + b
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = PythonAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.py");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.parameter_count, 2); // cls is excluded
    }
}
