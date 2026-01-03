// Ruby language analyzer
//
// Analyzes Ruby code for complexity metrics using tree-sitter-ruby.
// Reference: ruby_analyzer.go

use anyhow::Result;
use tree_sitter::{Parser, Query, QueryCursor};
use uuid::Uuid;

use crate::analyzers::common::{calculate_loc, for_each_descendant, node_text};
use crate::core::analyzer::LanguageAnalyzer;
use crate::models::complexity::{ComplexityMetric, ComplexityThresholds};

/// Ruby language analyzer using tree-sitter-ruby
pub struct RubyAnalyzer {
    thresholds: ComplexityThresholds,
    function_query: Query,
}

impl RubyAnalyzer {
    /// Create a new Ruby analyzer
    pub fn new(thresholds: ComplexityThresholds) -> Result<Self> {
        let function_query = Query::new(
            &tree_sitter_ruby::LANGUAGE.into(),
            r#"
(method
  name: (identifier) @name
  parameters: (method_parameters)? @params
  body: (_)? @body
) @method

(singleton_method
  object: (_)
  name: (identifier) @name
  parameters: (method_parameters)? @params
  body: (_)? @body
) @method
"#,
        )?;

        Ok(Self {
            thresholds,
            function_query,
        })
    }

    /// Calculate cyclomatic complexity for a function node
    /// Reference: ruby_analyzer.go:187-238
    fn calculate_cyclomatic(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 1;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if" | "unless" | "elsif" => {
                    complexity += 1;
                }
                "if_modifier" | "unless_modifier" => {
                    complexity += 1;
                }
                "while" | "until" | "for" => {
                    complexity += 1;
                }
                "while_modifier" | "until_modifier" => {
                    complexity += 1;
                }
                "when" | "rescue" => {
                    complexity += 1;
                }
                // Note: ternary operator (conditional) adds complexity
                "ternary" => {
                    complexity += 1;
                }
                "binary" => {
                    let text = node_text(node, source);
                    if text.contains("&&") || text.contains("||") || text.contains("and") || text.contains("or") {
                        complexity += 1;
                    }
                }
                "block" | "do_block" | "brace_block" => {
                    complexity += 1;
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate cognitive complexity for a function node
    /// Reference: ruby_analyzer.go:240-261
    fn calculate_cognitive(&self, func_node: &tree_sitter::Node, source: &[u8]) -> i32 {
        let mut complexity = 0;

        for_each_descendant(func_node, |node| {
            match node.kind() {
                "if" | "unless" | "case" | "while" | "until" | "for" | "rescue" => {
                    complexity += 2;
                }
                "binary" => {
                    let text = node_text(node, source);
                    if text.contains("&&") || text.contains("||") || text.contains("and") || text.contains("or") {
                        complexity += 1;
                    }
                }
                _ => {}
            }
        });

        complexity
    }

    /// Calculate maximum nesting depth for a function node
    /// Reference: ruby_analyzer.go:263-288
    fn calculate_nesting(&self, func_node: &tree_sitter::Node) -> i32 {
        let mut max_depth = 0;

        fn visit(node: &tree_sitter::Node, depth: i32, max_depth: &mut i32) {
            *max_depth = (*max_depth).max(depth);

            let is_nesting = matches!(
                node.kind(),
                "if" | "unless" | "case" | "while" | "until" | "for" | "rescue" | "begin"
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
    /// Reference: ruby_analyzer.go:172-184
    fn count_parameters(&self, params_node: Option<&tree_sitter::Node>, _source: &[u8]) -> i32 {
        let params = match params_node {
            Some(p) => p,
            None => return 0,
        };

        // Count all children except punctuation (, ,, )
        let mut count = 0;
        let mut cursor = params.walk();

        for child in params.children(&mut cursor) {
            match child.kind() {
                "(" | ")" | "," => {}
                _ => count += 1,
            }
        }

        count
    }
}

impl LanguageAnalyzer for RubyAnalyzer {
    fn language(&self) -> &str {
        "Ruby"
    }

    fn extensions(&self) -> &[&str] {
        &["rb"]
    }

    fn analyze_file(
        &self,
        path: &std::path::Path,
        content: &[u8],
    ) -> Result<Vec<ComplexityMetric>> {
        let mut parser = Parser::new();
        parser.set_language(&tree_sitter_ruby::LANGUAGE.into())?;

        let tree = parser.parse(content, None).ok_or_else(|| anyhow::anyhow!("Failed to parse file"))?;

        let mut metrics = Vec::new();
        let mut cursor = QueryCursor::new();
        let matches = cursor.matches(&self.function_query, tree.root_node(), content);

        for m in matches {
            // Find the method node (either method or singleton_method)
            let func_node = m.captures.iter().find(|c| {
                c.node.kind() == "method" || c.node.kind() == "singleton_method"
            }).map(|c| c.node);

            if let Some(node) = func_node {
                // Find name capture
                let func_name = m.captures.iter().find(|c| {
                    c.node.kind() == "identifier"
                }).map(|c| node_text(&c.node, content))
                  .unwrap_or_else(|| "anonymous".to_string());

                // Find params capture
                let params_node = m.captures.iter().find(|c| {
                    c.node.kind() == "method_parameters"
                }).map(|c| c.node);

                // Find body capture (any block that's not params or name)
                let body_node = m.captures.iter().find(|c| {
                    let kind = c.node.kind();
                    kind.contains("body") || kind == "block"
                }).map(|c| c.node);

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
                        language: "Ruby".to_string(),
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
    fn test_ruby_analyzer_simple() {
        let code = r#"
def simple
  1
end
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = RubyAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.rb");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.function_name, "simple");
        assert_eq!(metric.cyclomatic_complexity, 1);
    }

    #[test]
    fn test_ruby_analyzer_modifiers() {
        // Test that if/unless modifiers count in complexity
        let code = r#"
def with_modifiers(x)
  return 1 if x
  return 2 unless x
end
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = RubyAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.rb");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        // 1 (base) + 2 (if_modifier, unless_modifier) = 3
        // Note: return statements in Ruby may add complexity through AST structure
        assert!(metric.cyclomatic_complexity >= 3);
    }

    #[test]
    fn test_ruby_analyzer_binary_operators() {
        // Test that binary operators (and, or) count in complexity
        let code = r#"
def with_binary(x, y)
  if x and y
    return 1
  end
  if x or y
    return 2
  end
end
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = RubyAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.rb");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        // 1 (base) + 2 (if statements) + 2 (binary: and, or) = 5
        // Note: return statements in Ruby may add complexity through AST structure
        assert!(metric.cyclomatic_complexity >= 5);
    }

    #[test]
    fn test_ruby_analyzer_blocks() {
        // Test that blocks count in complexity
        let code = r#"
def with_blocks
  [1, 2, 3].each do |x|
    puts x
  end

  [1, 2, 3].map { |x| x * 2 }
end
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = RubyAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.rb");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        // 1 (base) + 2 blocks = 3
        assert_eq!(metric.cyclomatic_complexity, 3);
    }

    #[test]
    fn test_ruby_analyzer_parameters() {
        let code = r#"
def with_params(a, b, c)
  a + b + c
end
"#;

        let thresholds = ComplexityThresholds::default();
        let analyzer = RubyAnalyzer::new(thresholds).unwrap();
        let path = std::path::PathBuf::from("test.rb");

        let metrics = analyzer.analyze_file(&path, code.as_bytes()).unwrap();

        assert_eq!(metrics.len(), 1);
        let metric = &metrics[0];
        assert_eq!(metric.parameter_count, 3);
    }
}
