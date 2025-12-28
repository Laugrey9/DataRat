// SQL query execution module using Polars SQLContext
use polars::prelude::*;
use anyhow::{Result, Context};

/// Execute SQL query on a LazyFrame
/// The LazyFrame is registered as table "df" in the SQL context
pub fn execute_sql(lf: &LazyFrame, query: &str) -> Result<DataFrame> {
    // Create SQL context
    let mut ctx = polars::sql::SQLContext::new();

    // Register the LazyFrame as table "df"
    ctx.register("df", lf.clone());

    // Execute query and get result as LazyFrame
    let result_lf = ctx.execute(query)
        .context("Failed to execute SQL query")?;

    // Collect result into DataFrame
    let result_df = result_lf.collect()
        .context("Failed to collect query results")?;

    Ok(result_df)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_select() {
        let df = df! {
            "id" => &[1, 2, 3, 4, 5],
            "name" => &["Alice", "Bob", "Charlie", "Diana", "Eve"],
            "age" => &[30, 25, 35, 28, 40],
        }
        .unwrap();

        let lf = df.lazy();
        let result = execute_sql(&lf, "SELECT * FROM df WHERE age > 30").unwrap();

        assert_eq!(result.height(), 2); // Charlie (35) and Eve (40)
    }

    #[test]
    fn test_aggregation() {
        let df = df! {
            "id" => &[1, 2, 3, 4, 5],
            "value" => &[10, 20, 30, 40, 50],
        }
        .unwrap();

        let lf = df.lazy();
        let result = execute_sql(&lf, "SELECT AVG(value) as avg_value FROM df").unwrap();

        assert_eq!(result.height(), 1);
        // Average of 10, 20, 30, 40, 50 = 30
    }

    #[test]
    fn test_invalid_query() {
        let df = df! {
            "id" => &[1, 2, 3],
        }
        .unwrap();

        let lf = df.lazy();
        let result = execute_sql(&lf, "SELECT invalid_column FROM df");

        assert!(result.is_err());
    }
}
