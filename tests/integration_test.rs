// Integration tests for DataRat
use polars::prelude::*;
use std::io::Write;
use tempfile::Builder;
use anyhow::Result;

// Import modules from main crate
use datarat::data;
use datarat::filters;

#[test]
fn test_load_csv_basic() -> Result<()> {
    // Create temporary CSV file
    let mut file = Builder::new().suffix(".csv").tempfile()?;
    writeln!(file, "id,name,age,salary")?;
    writeln!(file, "1,Alice,30,50000")?;
    writeln!(file, "2,Bob,25,45000")?;
    writeln!(file, "3,Carol,35,60000")?;
    file.flush()?;

    // Load as LazyFrame
    let lf = data::load_lazy_frame(file.path())?;
    let df = lf.collect()?;

    // Verify dimensions
    assert_eq!(df.height(), 3, "Should have 3 rows");
    assert_eq!(df.width(), 4, "Should have 4 columns");

    // Verify column names
    let col_names = data::get_column_names(&df);
    assert_eq!(col_names, vec!["id", "name", "age", "salary"]);

    Ok(())
}

#[test]
fn test_load_csv_with_nulls() -> Result<()> {
    // Create CSV with null values
    let mut file = Builder::new().suffix(".csv").tempfile()?;
    writeln!(file, "id,score,status")?;
    writeln!(file, "1,95.5,active")?;
    writeln!(file, "2,,inactive")?;  // null score
    writeln!(file, "3,88.0,")?;       // null status
    file.flush()?;

    let lf = data::load_lazy_frame(file.path())?;
    let df = lf.collect()?;

    assert_eq!(df.height(), 3);

    // Check null counts
    let score_col = df.column("score")?;
    assert_eq!(score_col.null_count(), 1, "score should have 1 null");

    Ok(())
}

#[test]
fn test_preview_rows() -> Result<()> {
    // Create larger dataset
    let mut csv_data = String::from("id,value\n");
    for i in 1..=100 {
        csv_data.push_str(&format!("{},{}\n", i, i * 10));
    }

    let mut file = Builder::new().suffix(".csv").tempfile()?;
    write!(file, "{}", csv_data)?;
    file.flush()?;

    let lf = data::load_lazy_frame(file.path())?;

    // Preview only first 10 rows
    let preview = data::preview_rows(&lf, 10)?;
    assert_eq!(preview.height(), 10, "Preview should have exactly 10 rows");

    // Full collection should have all rows
    let full = lf.collect()?;
    assert_eq!(full.height(), 100, "Full dataset should have 100 rows");

    Ok(())
}

#[test]
fn test_compute_stats_numeric() -> Result<()> {
    // Create test DataFrame with known values
    let df = df! {
        "values" => &[10.0, 20.0, 30.0, 40.0, 50.0],
        "scores" => &[100, 200, 300, 400, 500],
    }?;

    let stats = data::compute_stats(&df)?;

    // Find stats for "values" column
    let values_stats = stats.iter()
        .find(|s| s.col_name == "values")
        .expect("Should find values column");

    // Verify statistics
    assert_eq!(values_stats.count, 5);
    assert_eq!(values_stats.null_count, 0);
    assert_eq!(values_stats.null_pct, 0.0);

    // Mean should be 30.0
    assert!(values_stats.mean.is_some());
    let mean = values_stats.mean.unwrap();
    assert!((mean - 30.0).abs() < 0.001, "Mean should be ~30.0, got {}", mean);

    // Min/Max
    assert_eq!(values_stats.min, Some(10.0));
    assert_eq!(values_stats.max, Some(50.0));

    // Median should be 30.0
    assert!(values_stats.median.is_some());
    let median = values_stats.median.unwrap();
    assert!((median - 30.0).abs() < 0.001, "Median should be ~30.0, got {}", median);

    Ok(())
}

#[test]
fn test_compute_stats_categorical() -> Result<()> {
    let df = df! {
        "name" => &["Alice", "Bob", "Alice", "Carol", "Bob"],
        "city" => &["NYC", "LA", "NYC", "SF", "LA"],
    }?;

    let stats = data::compute_stats(&df)?;

    let name_stats = stats.iter()
        .find(|s| s.col_name == "name")
        .expect("Should find name column");

    // Categorical stats
    assert_eq!(name_stats.count, 5);
    assert!(name_stats.mean.is_none(), "Categorical should not have mean");
    assert!(name_stats.unique_count.is_some());
    assert_eq!(name_stats.unique_count.unwrap(), 3, "Should have 3 unique names");

    Ok(())
}

#[test]
fn test_compute_stats_with_nulls() -> Result<()> {
    let df = df! {
        "values" => &[Some(10.0), None, Some(30.0), Some(40.0), None],
    }?;

    let stats = data::compute_stats(&df)?;
    let values_stats = &stats[0];

    assert_eq!(values_stats.count, 5);
    assert_eq!(values_stats.null_count, 2);
    assert_eq!(values_stats.null_pct, 40.0);

    // Mean of non-null values: (10 + 30 + 40) / 3 = 26.666...
    assert!(values_stats.mean.is_some());
    let mean = values_stats.mean.unwrap();
    assert!((mean - 26.666).abs() < 0.01, "Mean should be ~26.67, got {}", mean);

    Ok(())
}

#[test]
fn test_filter_numeric_greater_than() -> Result<()> {
    let df = df! {
        "age" => &[25, 30, 35, 40, 45],
        "name" => &["Alice", "Bob", "Carol", "Dave", "Eve"],
    }?;

    let lf = df.lazy();

    // Filter: age > 30
    let filtered_lf = filters::parse_and_apply_filter(lf, "age > 30")?;
    let result = filtered_lf.collect()?;

    // Should have 3 rows (35, 40, 45)
    assert_eq!(result.height(), 3);

    // Verify ages are all > 30
    let ages = result.column("age")?.i32()?;
    for age in ages.into_iter().flatten() {
        assert!(age > 30, "Age {} should be > 30", age);
    }

    Ok(())
}

#[test]
fn test_filter_numeric_less_than_or_equal() -> Result<()> {
    let df = df! {
        "salary" => &[30000, 45000, 50000, 60000, 75000],
    }?;

    let lf = df.lazy();
    let filtered_lf = filters::parse_and_apply_filter(lf, "salary <= 50000")?;
    let result = filtered_lf.collect()?;

    assert_eq!(result.height(), 3); // 30000, 45000, 50000

    Ok(())
}

#[test]
fn test_filter_string_equality() -> Result<()> {
    let df = df! {
        "country" => &["Spain", "USA", "Spain", "France", "USA"],
        "value" => &[1, 2, 3, 4, 5],
    }?;

    let lf = df.lazy();

    // Filter: country == Spain
    let filtered_lf = filters::parse_and_apply_filter(lf, "country == Spain")?;
    let result = filtered_lf.collect()?;

    assert_eq!(result.height(), 2);

    // Verify all are "Spain"
    let countries = result.column("country")?.str()?;
    for country in countries.into_iter().flatten() {
        assert_eq!(country, "Spain");
    }

    Ok(())
}

#[test]
fn test_filter_string_not_equal() -> Result<()> {
    let df = df! {
        "status" => &["active", "inactive", "active", "pending"],
    }?;

    let lf = df.lazy();
    let filtered_lf = filters::parse_and_apply_filter(lf, "status != active")?;
    let result = filtered_lf.collect()?;

    assert_eq!(result.height(), 2); // inactive, pending

    Ok(())
}

#[test]
fn test_filter_chaining() -> Result<()> {
    let df = df! {
        "age" => &[20, 25, 30, 35, 40, 45],
        "salary" => &[30000, 35000, 45000, 50000, 60000, 70000],
    }?;

    let lf = df.lazy();

    // Apply multiple filters (AND logic)
    let filtered_lf = filters::parse_and_apply_filter(lf, "age >= 30")?;
    let filtered_lf = filters::parse_and_apply_filter(filtered_lf, "salary < 60000")?;
    let result = filtered_lf.collect()?;

    // Should have rows where age >= 30 AND salary < 60000
    // That's: (30, 45000), (35, 50000) = 2 rows
    assert_eq!(result.height(), 2);

    Ok(())
}

#[test]
fn test_filter_invalid_format() {
    let df = df! {
        "age" => &[25, 30, 35],
    }.unwrap();

    let lf = df.lazy();

    // Invalid filter (missing value)
    let result = filters::parse_and_apply_filter(lf, "age >");
    assert!(result.is_err(), "Should fail with invalid format");
}

#[test]
fn test_histogram_basic() -> Result<()> {
    let df = df! {
        "values" => &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0],
    }?;

    let histogram = data::compute_histogram(&df, "values", 5)?;

    // Should have 5 bins
    assert_eq!(histogram.len(), 5);

    // Total count should equal number of values
    let total_count: u64 = histogram.iter().map(|(_, count)| count).sum();
    assert_eq!(total_count, 10);

    Ok(())
}

#[test]
fn test_histogram_non_numeric_column() {
    let df = df! {
        "names" => &["Alice", "Bob", "Carol"],
    }.unwrap();

    let result = data::compute_histogram(&df, "names", 10);
    assert!(result.is_err(), "Should fail on non-numeric column");
}

#[test]
fn test_histogram_single_value() -> Result<()> {
    // All values are the same
    let df = df! {
        "constant" => &[42.0, 42.0, 42.0, 42.0],
    }?;

    let histogram = data::compute_histogram(&df, "constant", 10)?;

    // Should have 1 bin with all values
    assert_eq!(histogram.len(), 1);
    assert_eq!(histogram[0].1, 4);

    Ok(())
}

#[test]
fn test_export_to_csv() -> Result<()> {
    let df = df! {
        "id" => &[1, 2, 3],
        "name" => &["Alice", "Bob", "Carol"],
        "score" => &[95.5, 87.0, 92.5],
    }?;

    // Export to temporary file
    let temp_file = Builder::new().suffix(".csv").tempfile()?;
    let temp_path = temp_file.path();

    data::export_to_csv(&df, temp_path)?;

    // Read back and verify
    let lf = data::load_lazy_frame(temp_path)?;
    let loaded_df = lf.collect()?;

    assert_eq!(loaded_df.height(), 3);
    assert_eq!(loaded_df.width(), 3);

    let col_names = data::get_column_names(&loaded_df);
    assert_eq!(col_names, vec!["id", "name", "score"]);

    Ok(())
}

#[test]
fn test_get_row_count() -> Result<()> {
    let mut csv_data = String::from("id\n");
    for i in 1..=500 {
        csv_data.push_str(&format!("{}\n", i));
    }

    let mut file = Builder::new().suffix(".csv").tempfile()?;
    write!(file, "{}", csv_data)?;
    file.flush()?;

    let lf = data::load_lazy_frame(file.path())?;
    let count = data::get_row_count(&lf)?;

    assert_eq!(count, 500);

    Ok(())
}
