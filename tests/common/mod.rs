// Common test utilities
//
// This module provides shared testing utilities.

use std::path::Path;

#[test]
fn testdata_symlink_exists() {
    let testdata_path = Path::new("testdata-go");
    assert!(
        testdata_path.exists(),
        "Please symlink Go testdata: ln -s ../cmd/debtdrone/testdata/ testdata-go"
    );
}
