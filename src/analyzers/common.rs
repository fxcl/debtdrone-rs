// Common tree-sitter utilities
//
// This module provides shared utilities for tree-sitter based analyzers.

use tree_sitter::Node;

/// Extract node text as a String
pub fn node_text(node: &Node, source: &[u8]) -> String {
    String::from_utf8_lossy(&source[node.byte_range()]).to_string()
}

/// Calculate lines of code for a node
pub fn calculate_loc(node: &Node) -> i32 {
    let start_row = node.start_position().row;
    let end_row = node.end_position().row;
    (end_row - start_row + 1) as i32
}

/// Traverse all descendants of a node using a cursor
/// This replaces the deprecated `descendants()` method from tree-sitter 0.20
pub fn for_each_descendant<F>(node: &Node, mut f: F)
where
    F: FnMut(&Node),
{
    let mut cursor = node.walk();
    loop {
        f(&cursor.node());

        if !cursor.goto_first_child() {
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return;
                }
            }
        }
    }
}

/// Traverse all descendants of a node and collect results
pub fn traverse_descendants<T, F>(node: &Node, mut f: F) -> Vec<T>
where
    T: Default,
    F: FnMut(&Node) -> T,
{
    let mut results = Vec::new();
    let mut cursor = node.walk();

    loop {
        results.push(f(&cursor.node()));

        if !cursor.goto_first_child() {
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    return results;
                }
            }
        }
    }
}
