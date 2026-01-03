// Language-specific complexity analyzers
//
// This module contains analyzers for different programming languages,
// each implementing the LanguageAnalyzer trait using tree-sitter.

pub mod common;
pub mod factory;
pub mod go;
pub mod javascript;
pub mod php;
pub mod python;
pub mod ruby;
pub mod rust;
pub mod csharp;
// TODO: Swift analyzer blocked by tree-sitter version incompatibility
// All available Swift crates use incompatible tree-sitter versions
// pub mod swift;

// Supporting analyzers
pub mod line_counter;
