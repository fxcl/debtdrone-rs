// C# language analyzer
//
// Analyzes C# code for complexity metrics using tree-sitter-c-sharp.
// Reference: csharp_analyzer.go

use anyhow::Result;
use tree_sitter::{Parser, Query, QueryCursor};
use uuid::Uuid;

use crate::analyzers::common::{calculate_loc, for_each_descendant, node_text};
use crate::core::analyzer::LanguageAnalyzer;
use crate::models::complexity::{ComplexityMetric, ComplexityThresholds};

/// C# language analyzer using tree-sitter-c-sharp
pub struct CSharpAnalyzer {
    thresholds: ComplexityThresholds,
    function_query: Query,
}

impl CSharpAnalyzer {
    /// Create a new C# analyzer
    pub fn new(thresholds: ComplexityThresholds) -> Result<Self> {
        let function_query = Query::new(
            &tree_sitter_c_sharp::LANGUAGE.into(),
            r#"
(method_declaration name: (_) @name body: (_) @body)
(local_function_statement name: (_) @name body: (_) @body)
(constructor_declaration name: (_) @name body: (_) @body)
"#,
        )?;

        Ok(Self {
            thresholds,
            function_query,
        })
    }

    /// Calculate cyclomatic complexity for a function node
    /// Reference: csharp_analyzer.go:149-180
    fn calculate_cyclomatic(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 1;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "for_statement" | "foreach_statement" |
                "while_statement" | "do_statement" | "catch_clause" => {
                    complexity += 1;
                }
                "conditional_expression" => {
                    complexity += 1;
                }
                "case_switch_label" => {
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
    /// Reference: csharp_analyzer.go:182-202
    fn calculate_cognitive(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 0;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if_statement" | "for_statement" | "foreach_statement" |
                "while_statement" | "do_statement" | "case_switch_label" |
                "catch_clause" => {
                    complexity += 2;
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
    /// Reference: csharp_analyzer.go:204-229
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
    /// Reference: csharp_analyzer.go:138-146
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

impl LanguageAnalyzer for CSharpAnalyzer {
    fn language(&self) -> &str {
        "C#"
    }

    fn extensions(&self) -> &[&str] {
        &["cs"]
    }

    fn analyze_file(
        &self,
        path: &std::path::Path,
        content: &[u8],
    ) -> Result<Vec<ComplexityMetric>> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_c_sharp::LANGUAGE.into())?;

        let tree = parser.parse(content, None).ok_or_else(|| anyhow::anyhow!("Failed to parse file"))?;

        let mut metrics = Vec::new();
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&self.function_query, tree.root_node(), content);

        for m in matches {
            // The query captures are: @name (index 0), @body (index 1)
            let name_node = m.captures.first().map(|c| c.node);

            if let Some(name_node) = name_node {
                // Get the function name from the name capture
                let func_name = node_text(&name_node, content);

                // Find the actual function node (parent of name)
                let func_node = name_node.parent().and_then(|parent| {
                    match parent.kind() {
                        "method_declaration" | "local_function_statement" | "constructor_declaration" => {
                            Some(parent)
                        }
                        _ => None,
                    }
                });

                if let Some(node) = func_node {
                    // Find body capture
                    let body_node = m.captures.iter().find(|c| {
                        let kind = c.node.kind();
                        kind == "block" || kind.ends_with("_statement")
                    }).map(|c| c.node);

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
                            language: "C#".to_string(),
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
    fn test_csharp_analyzer_simple() {
        let code = r#"
public class Test {
    public void Simple() {
        return;
    }
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = CSharpAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.cs");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "Simple");
        assert_eq!(metric.cyclomatic_complexity, 1);
    }

    #[test]
    fn test_csharp_analyzer_with_if() {
        let code = r#"
public class Test {
    public int WithIf(int x) {
        if (x > 0) {
            return 1;
        }
        return 0;
    }
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = CSharpAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.cs");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.cyclomatic_complexity, 2); // 1 (base) + 1 (if)
        assert_eq!(metric.cognitive_complexity, Some(2)); // if = 2
    }

    #[test]
    fn test_csharp_analyzer_null_coalescing() {
        let code = r#"
public class Test {
    public string WithNullCoalescing(string s) {
        return s ?? "default";
    }
}
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = CSharpAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.cs");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.cyclomatic_complexity, 2); // 1 (base) + 1 (??)
    }
}
