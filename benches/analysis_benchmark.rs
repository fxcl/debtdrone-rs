// Performance benchmarks for DebtDrone analysis
//
// Uses Criterion.rs to measure:
// - Analysis throughput (files/second)
// - Memory usage
// - Startup time
// - Comparison with different repository sizes

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use debtdrone::analyzers::line_counter;
use debtdrone::analyzers::factory;
use debtdrone::models::complexity::ComplexityThresholds;
use std::path::Path;
use std::time::Duration;

fn bench_line_counter(c: &mut Criterion) {
    let mut group = c.benchmark_group("line_counter");

    for size in [10, 100, 1000].iter() {
        let dir = tempfile::TempDir::new().unwrap();

        // Create test files
        for i in 0..*size {
            let file = dir.path().join(format!("test_{}.rs", i));
            std::fs::write(&file, format!("fn test_{}() {{\n    println!(\"test\");\n}}\n", i)).unwrap();
        }

        group.bench_with_input(BenchmarkId::from_parameter(size), dir.path(), |b, path| {
            b.iter(|| {
                black_box(line_counter::count_lines(black_box(path)).unwrap())
            });
        });
    }

    group.finish();
}

fn bench_factory_creation(c: &mut Criterion) {
    let thresholds = ComplexityThresholds::default();
    let mut group = c.benchmark_group("factory");

    group.bench_function("create_go_analyzer", |b| {
        b.iter(|| {
            black_box(factory::create_analyzer("go", black_box(&thresholds)).unwrap())
        });
    });

    group.bench_function("create_python_analyzer", |b| {
        b.iter(|| {
            black_box(factory::create_analyzer("python", black_box(&thresholds)).unwrap())
        });
    });

    group.bench_function("create_rust_analyzer", |b| {
        b.iter(|| {
            black_box(factory::create_analyzer("rust", black_box(&thresholds)).unwrap())
        });
    });

    group.finish();
}

fn bench_language_detection(c: &mut Criterion) {
    let mut group = c.benchmark_group("detection");

    let small_dir = tempfile::TempDir::new().unwrap();
    for lang in &["go", "py", "rs", "js"] {
        let file = small_dir.path().join(format!("test.{}", lang));
        std::fs::write(&file, "test").unwrap();
    }

    group.bench_function("detect_small_repo", |b| {
        b.iter(|| {
            black_box(debtdrone::utils::detection::detect_languages(black_box(small_dir.path())).unwrap())
        });
    });

    group.finish();
}

fn bench_analysis_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("throughput");
    group.measurement_time(Duration::from_secs(30));
    group.sample_size(20);

    let dir = tempfile::TempDir::new().unwrap();

    // Create repository with 100 Rust files
    for i in 0..100 {
        let file = dir.path().join(format!("file_{}.rs", i));
        std::fs::write(&file, format!(r#"
pub fn function_{}(x: i32) -> i32 {{
    if x > 0 {{
        x + 1
    }} else {{
        x - 1
    }}
}}
"#, i)).unwrap();
    }

    group.bench_function("analyze_100_files", |b| {
        b.iter(|| {
            let files: Vec<_> = std::fs::read_dir(dir.path())
                .unwrap()
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .map(|e| e.path())
                .collect();

            for file_path in files {
                let content = std::fs::read(&file_path).unwrap();
                if let Ok(Some(analyzer)) = factory::analyzer_for_path(&file_path, &ComplexityThresholds::default()) {
                    let _ = analyzer.analyze_file(&file_path, &content);
                }
            }
        });
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_line_counter,
    bench_factory_creation,
    bench_language_detection,
    bench_analysis_throughput
);
criterion_main!(benches);
