// Polars wrappers for data operations
use polars::prelude::*;
use std::path::Path;
use anyhow::{Result, Context, bail};

/// Load a file as a LazyFrame based on its extension
/// Supports: CSV, Parquet, JSON, JSONL
pub fn load_lazy_frame(path: &Path) -> Result<LazyFrame> {
    let extension = path
        .extension()
        .and_then(|s| s.to_str())
        .context("Invalid file extension")?;

    match extension.to_lowercase().as_str() {
        "csv" => {
            // Lazy CSV reader with automatic schema inference
            LazyCsvReader::new(path.to_str().unwrap())
                .with_has_header(true)
                .with_infer_schema_length(Some(1000))
                .finish()
                .context("Failed to load CSV file")
        }
        "parquet" => {
            // Scan Parquet file (memory-mapped for efficiency)
            LazyFrame::scan_parquet(path.to_str().unwrap(), Default::default())
                .context("Failed to load Parquet file")
        }
        "json" | "jsonl" => {
            // JSON Lines reader (one JSON object per line)
            LazyJsonLineReader::new(path.to_str().unwrap())
                .finish()
                .context("Failed to load JSON file")
        }
        _ => bail!(
            "Unsupported file format: '{}'. Supported formats: CSV, Parquet, JSON, JSONL",
            extension
        ),
    }
}

/// Get the row count efficiently (without loading all data)
/// This collects only the count aggregation, not the entire dataset
pub fn get_row_count(lf: &LazyFrame) -> Result<usize> {
    let count_df = lf
        .clone()
        .select([col("*").count().alias("count")])
        .collect()
        .context("Failed to count rows")?;

    let count_series = count_df
        .column("count")
        .context("Count column not found")?;

    let count = count_series
        .u32()
        .context("Count is not u32")?
        .get(0)
        .context("Count value not found")?;

    Ok(count as usize)
}

/// Get column names from a DataFrame
/// Note: For LazyFrame, you need to collect first or use preview_rows
pub fn get_column_names(df: &DataFrame) -> Vec<String> {
    df.get_column_names()
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// Preview the first N rows of a LazyFrame
/// This materializes only the first N rows, not the entire dataset
pub fn preview_rows(lf: &LazyFrame, n: usize) -> Result<DataFrame> {
    lf.clone()
        .limit(n as u32)
        .collect()
        .context("Failed to preview rows")
}

/// Statistics for a single column
#[derive(Debug, Clone)]
pub struct ColumnStats {
    pub col_name: String,
    pub dtype: String,
    pub count: usize,
    pub null_count: usize,
    pub null_pct: f64,
    // Numeric stats (None for non-numeric columns)
    pub mean: Option<f64>,
    pub std: Option<f64>,
    pub min: Option<f64>,
    pub q25: Option<f64>,      // 25th percentile (Q1)
    pub median: Option<f64>,   // 50th percentile (Q2)
    pub q75: Option<f64>,      // 75th percentile (Q3)
    pub max: Option<f64>,
    // Categorical stats (for non-numeric)
    pub unique_count: Option<usize>,
}

/// Compute descriptive statistics for all columns in a DataFrame
pub fn compute_stats(df: &DataFrame) -> Result<Vec<ColumnStats>> {
    let mut stats_vec = Vec::new();

    for col in df.get_columns() {
        let col_name = col.name().to_string();
        let dtype = format!("{:?}", col.dtype());
        let count = col.len();
        let null_count = col.null_count();
        let null_pct = if count > 0 {
            (null_count as f64 / count as f64) * 100.0
        } else {
            0.0
        };

        // Check if column is numeric
        let is_numeric = matches!(
            col.dtype(),
            DataType::Int8
                | DataType::Int16
                | DataType::Int32
                | DataType::Int64
                | DataType::UInt8
                | DataType::UInt16
                | DataType::UInt32
                | DataType::UInt64
                | DataType::Float32
                | DataType::Float64
        );

        let (mean, std, min, q25, median, q75, max, unique_count) = if is_numeric {
            // Compute numeric statistics
            let series_f64 = col.cast(&DataType::Float64).ok();

            let mean = series_f64.as_ref().and_then(|s| s.mean());
            let std = series_f64.as_ref().and_then(|s| s.std(1)); // 1 = sample std

            // Min/Max
            let min = series_f64
                .as_ref()
                .and_then(|s| s.min::<f64>().ok())
                .flatten();
            let max = series_f64
                .as_ref()
                .and_then(|s| s.max::<f64>().ok())
                .flatten();

            // Quantiles (Q1, median, Q3)
            // Note: In Polars 0.43, we compute quantiles via sort + index
            // For simplicity, we'll skip q25/q75 for now or use approximate methods
            let q25 = None; // Placeholder - would need custom implementation
            let median = series_f64
                .as_ref()
                .and_then(|s| s.median());
            let q75 = None; // Placeholder - would need custom implementation

            (mean, std, min, q25, median, q75, max, None)
        } else {
            // For non-numeric, compute unique count
            let unique_count = col.n_unique().ok();
            (None, None, None, None, None, None, None, unique_count)
        };

        stats_vec.push(ColumnStats {
            col_name,
            dtype,
            count,
            null_count,
            null_pct,
            mean,
            std,
            min,
            q25,
            median,
            q75,
            max,
            unique_count,
        });
    }

    Ok(stats_vec)
}

/// Get memory usage estimate (approximate)
pub fn get_memory_usage(df: &DataFrame) -> usize {
    df.estimated_size()
}

/// Export DataFrame to CSV file
pub fn export_to_csv(df: &DataFrame, path: &std::path::Path) -> Result<()> {
    use std::fs::File;
    use polars::prelude::CsvWriter;
    use polars::prelude::SerWriter;

    let mut file = File::create(path)
        .context(format!("Failed to create file: {}", path.display()))?;

    // Clone DataFrame to get mutable reference (CsvWriter needs &mut)
    let mut df_clone = df.clone();

    CsvWriter::new(&mut file)
        .include_header(true)
        .with_separator(b',')
        .finish(&mut df_clone)
        .context("Failed to write CSV data")?;

    Ok(())
}

/// Compute histogram for a numeric column
/// Returns Vec<(bin_label, count)> for rendering
pub fn compute_histogram(df: &DataFrame, col_name: &str, bins: usize) -> Result<Vec<(String, u64)>> {
    // Get column
    let col = df.column(col_name)
        .context(format!("Column '{}' not found", col_name))?;

    // Validate it's numeric
    let is_numeric = matches!(
        col.dtype(),
        DataType::Int8 | DataType::Int16 | DataType::Int32 | DataType::Int64
            | DataType::UInt8 | DataType::UInt16 | DataType::UInt32 | DataType::UInt64
            | DataType::Float32 | DataType::Float64
    );

    if !is_numeric {
        bail!("Column '{}' is not numeric (type: {:?})", col_name, col.dtype());
    }

    // Cast to Float64 for calculations
    let series_f64 = col.cast(&DataType::Float64)
        .context("Failed to cast column to Float64")?;

    // Get min and max
    let min_val = series_f64.min::<f64>()
        .context("Failed to get min value")?
        .context("Min value is None")?;
    let max_val = series_f64.max::<f64>()
        .context("Failed to get max value")?
        .context("Max value is None")?;

    // Handle edge case: all values are the same
    if (max_val - min_val).abs() < 1e-10 {
        return Ok(vec![
            (format!("{:.2}", min_val), series_f64.len() as u64)
        ]);
    }

    // Calculate bin width
    let bin_width = (max_val - min_val) / bins as f64;

    // Initialize bin counts
    let mut bin_counts = vec![0u64; bins];

    // Count values in each bin
    for i in 0..series_f64.len() {
        if let Some(value) = series_f64.get(i).ok().and_then(|v| {
            match v {
                AnyValue::Float64(f) => Some(f),
                AnyValue::Float32(f) => Some(f as f64),
                _ => None,
            }
        }) {
            // Skip nulls
            if value.is_nan() {
                continue;
            }

            // Calculate which bin this value belongs to
            let mut bin_idx = ((value - min_val) / bin_width).floor() as usize;

            // Edge case: max value goes in last bin
            if bin_idx >= bins {
                bin_idx = bins - 1;
            }

            bin_counts[bin_idx] += 1;
        }
    }

    // Build result with labels
    let mut result = Vec::new();
    for (i, count) in bin_counts.iter().enumerate() {
        let bin_start = min_val + (i as f64 * bin_width);
        let label = if bin_width >= 1.0 {
            format!("{:.0}", bin_start)
        } else {
            format!("{:.2}", bin_start)
        };
        result.push((label, *count));
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_load_csv() {
        // Create temporary CSV file
        let mut file = NamedTempFile::new().unwrap();
        writeln!(file, "id,name,age").unwrap();
        writeln!(file, "1,Alice,30").unwrap();
        writeln!(file, "2,Bob,25").unwrap();
        file.flush().unwrap();

        // Load as LazyFrame
        let lf = load_lazy_frame(file.path()).unwrap();
        let df = lf.collect().unwrap();

        assert_eq!(df.height(), 2);
        assert_eq!(df.width(), 3);
    }

    #[test]
    fn test_preview_rows() {
        // Create test DataFrame
        let df = df! {
            "a" => &[1, 2, 3, 4, 5],
            "b" => &["x", "y", "z", "w", "v"],
        }
        .unwrap();

        let lf = df.lazy();
        let preview = preview_rows(&lf, 3).unwrap();

        assert_eq!(preview.height(), 3);
        assert_eq!(preview.width(), 2);
    }
}
