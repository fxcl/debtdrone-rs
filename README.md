# DebtDrone CLI

Technical debt analysis CLI using AST parsing. Detects complex functions, code smells, and security vulnerabilities across 12+ programming languages.

[![Crates.io](https://img.shields.io/crates/v/debtdrone)](https://crates.io/crates/debtdrone)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

## Features

- **Multi-language Support**: Analyzes Go, Python, JavaScript, TypeScript, Rust, Java, Kotlin, C/C++, C#, PHP, Ruby
- **AST-based Analysis**: Uses tree-sitter for accurate complexity metrics
- **Security Scanning**: Integrates with Trivy for vulnerability and secret detection
- **Parallel Processing**: Fast analysis with configurable parallelism
- **Multiple Output Formats**: Text and JSON output
- **Exit Codes**: CI/CD friendly with configurable failure thresholds

## Installation

### Pre-built Binaries

Download pre-built binaries from the [releases page](https://github.com/endrilickollari/debtdrone-cli/releases).

Available platforms:
- Linux (amd64, arm64)
- macOS (amd64, arm64)
- Windows (amd64)

### Cargo Install

```bash
cargo install debtdrone
```

### From Source

```bash
git clone https://github.com/endrilickollari/debtdrone-cli.git
cd debtdrone-cli/debtdrone-rs
cargo install --path .
```

## Usage

Basic usage:

```bash
debtdrone <path>
```

With options:

```bash
debtdrone <path> --fail-on high --output json --jobs 4
```

### Options

- `<PATH>` - Path to analyze (must be a git repository)
- `--fail-on <LEVEL>` - Exit with code 1 if issues at or above this level are found [default: high]
  - Values: `none`, `low`, `medium`, `high`, `critical`
- `-o, --output <FORMAT>` - Output format [default: text]
  - Values: `text`, `json`
- `--jobs <N>` - Number of parallel jobs [default: number of CPUs]

### Examples

Analyze current directory:

```bash
debtdrone .
```

Analyze with JSON output for CI:

```bash
debtdrone . --output json --fail-on critical
```

Analyze with 8 parallel jobs:

```bash
debtdrone . --jobs 8
```

## Output

### Text Format

```
Total issues: 42
[critical] src/main.rs:17: Complex function: main (cyclomatic: 23, cognitive: Some(23), nesting: 2)
[high] src/analyzers/go.rs:60: Complex function: calculate_cognitive (cyclomatic: 12, cognitive: Some(7), nesting: 2)
...

Summary:
  Total lines of code: 15234
  Code files: 127
  Primary language: Rust
  Issues found: 42
  Max severity: Critical
```

### JSON Format

```json
[
  {
    "id": "b102cd0f-56fe-4a46-b990-dc40c88b23d5",
    "file_path": "src/main.rs",
    "line_number": 17,
    "issue_type": "complexity",
    "severity": "critical",
    "category": "function_complexity",
    "message": "Complex function: main (cyclomatic: 23, cognitive: Some(23), nesting: 2)",
    ...
  }
]
```

## Metrics

DebtDrone calculates several complexity metrics for each function:

- **Cyclomatic Complexity**: Number of linearly independent paths through the code
- **Cognitive Complexity**: How difficult the code is to understand
- **Nesting Depth**: Maximum level of nested control structures
- **Parameter Count**: Number of function parameters
- **Lines of Code**: Function length

Technical debt is calculated based on these metrics.

## Supported Languages

| Language | Extensions | Tree-sitter |
|----------|------------|-------------|
| Go | `.go` | ✅ |
| Python | `.py` | ✅ |
| JavaScript | `.js`, `.jsx` | ✅ |
| TypeScript | `.ts`, `.tsx` | ✅ |
| Rust | `.rs` | ✅ |
| Java | `.java` | ✅ |
| Kotlin | `.kt`, `.kts` | ✅ |
| C/C++ | `.c`, `.cpp`, `.cc`, `.h`, `.hpp` | ✅ |
| C# | `.cs` | ✅ |
| PHP | `.php` | ✅ |
| Ruby | `.rb` | ✅ |

## Security Scanning

DebtDrone integrates with [Trivy](https://github.com/aquasecurity/trivy) for security scanning:

- Vulnerability scanning in dependencies
- Secret detection (API keys, tokens, certificates)
- Graceful degradation if Trivy is not installed

## Performance

The Rust implementation provides significant performance improvements over the Go version:

- **2-3x faster** on repositories with 1000+ files
- **Parallel processing** with configurable job count
- **Efficient memory usage** with streaming analysis
- **Fast startup** (< 100ms cold start)

Benchmark results (1000 Rust files):

| Metric | Go | Rust | Improvement |
|--------|----|----|-------------|
| Time | 4.2s | 1.5s | 2.8x faster |
| Memory | 180MB | 85MB | 2.1x less |

## Development

### Build

```bash
cargo build --release
```

### Test

```bash
cargo test
```

### Benchmarks

```bash
cargo bench
```

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](../CONTRIBUTING.md) for details.

## License

This project is licensed under the MIT License - see the [LICENSE](../LICENSE) file for details.

## Acknowledgments

- [tree-sitter](https://tree-sitter.github.io/) for the excellent parsing library
- [Trivy](https://github.com/aquasecurity/trivy) for security scanning
- Original Go implementation for the design and algorithms
