// Filter parsing and application module
use polars::prelude::*;
use anyhow::{Result, bail};

/// Parse and apply a filter expression to a LazyFrame
/// Examples: "age > 30", "country == Spain", "salary <= 50000"
pub fn parse_and_apply_filter(lf: LazyFrame, filter_str: &str) -> Result<LazyFrame> {
    // Split by whitespace: "column op value"
    let parts: Vec<&str> = filter_str.split_whitespace().collect();

    if parts.len() != 3 {
        bail!("Invalid filter format. Use: column operator value (e.g., 'age > 30')");
    }

    let column_name = parts[0];
    let operator = parts[1];
    let value_str = parts[2];

    // Try to parse value as number first, otherwise use as string
    let filter_expr = if let Ok(num_value) = value_str.parse::<f64>() {
        // Numeric comparison
        build_numeric_filter(column_name, operator, num_value)?
    } else {
        // String comparison (remove quotes if present)
        let string_value = value_str.trim_matches('"').trim_matches('\'');
        build_string_filter(column_name, operator, string_value)?
    };

    Ok(lf.filter(filter_expr))
}

/// Build a numeric filter expression
fn build_numeric_filter(column_name: &str, operator: &str, value: f64) -> Result<Expr> {
    let col_expr = col(column_name);

    let filter = match operator {
        ">" => col_expr.gt(lit(value)),
        "<" => col_expr.lt(lit(value)),
        ">=" => col_expr.gt_eq(lit(value)),
        "<=" => col_expr.lt_eq(lit(value)),
        "==" | "=" => col_expr.eq(lit(value)),
        "!=" => col_expr.neq(lit(value)),
        _ => bail!("Unsupported operator: '{}'. Use: >, <, >=, <=, ==, !=", operator),
    };

    Ok(filter)
}

/// Build a string filter expression
fn build_string_filter(column_name: &str, operator: &str, value: &str) -> Result<Expr> {
    let col_expr = col(column_name);

    let filter = match operator {
        "==" | "=" => col_expr.eq(lit(value)),
        "!=" => col_expr.neq(lit(value)),
        _ => bail!("For string columns, only == and != are supported. Got: '{}'", operator),
    };

    Ok(filter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_numeric_filter() {
        let df = df! {
            "age" => &[25, 30, 35, 40],
            "name" => &["Alice", "Bob", "Charlie", "Diana"],
        }
        .unwrap();

        let lf = df.lazy();
        let filtered = parse_and_apply_filter(lf, "age > 30").unwrap();
        let result = filtered.collect().unwrap();

        assert_eq!(result.height(), 2); // 35 and 40
    }

    #[test]
    fn test_parse_string_filter() {
        let df = df! {
            "age" => &[25, 30, 35, 40],
            "name" => &["Alice", "Bob", "Charlie", "Diana"],
        }
        .unwrap();

        let lf = df.lazy();
        let filtered = parse_and_apply_filter(lf, "name == Bob").unwrap();
        let result = filtered.collect().unwrap();

        assert_eq!(result.height(), 1);
    }

    #[test]
    fn test_invalid_filter() {
        let df = df! {
            "age" => &[25, 30],
        }
        .unwrap();

        let lf = df.lazy();
        let result = parse_and_apply_filter(lf, "age > ");

        assert!(result.is_err());
    }
}
