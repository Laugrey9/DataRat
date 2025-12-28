// Application state container
use polars::prelude::*;
use std::path::PathBuf;
use anyhow::Context;
use crate::data;

/// Application mode state machine
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    /// Normal navigation mode
    Normal,
    /// Filter input mode
    Filter,
    /// SQL query input mode
    Query,
    /// Help screen mode
    Help,
}

/// Main application state
pub struct App {
    // Data
    /// Path to the loaded file
    pub file_path: PathBuf,
    /// Lazy DataFrame (expression tree, not materialized)
    pub lazy_frame: Option<LazyFrame>,
    /// Cached materialized view for rendering (preview of data)
    pub current_df: Option<DataFrame>,

    // UI state
    /// Current application mode
    pub mode: AppMode,
    /// Flag to signal application should quit
    pub should_quit: bool,
    /// Vertical scroll offset (row index)
    pub scroll_offset: usize,
    /// Currently selected row
    pub selected_row: usize,
    /// Currently selected column
    pub selected_col: usize,

    // Features
    /// Active filters (expressions like "age > 30")
    pub filters: Vec<String>,
    /// Filter input buffer
    pub filter_input: String,
    /// Query input buffer
    pub query_input: String,
    /// Query result DataFrame
    pub query_result: Option<DataFrame>,
    /// Dark theme enabled
    pub theme_dark: bool,
    /// Show histogram
    pub show_histogram: bool,
    /// Histogram data (bin_label, count)
    pub histogram_data: Vec<(String, u64)>,
    /// Number of histogram bins
    pub histogram_bins: usize,
    /// Column name for histogram
    pub histogram_column: Option<String>,

    // Statistics
    /// Cached column statistics
    pub stats: Option<Vec<data::ColumnStats>>,

    // Error handling
    /// Error message to display in status bar
    pub error_message: Option<String>,
}

impl App {
    /// Create a new App instance with default values
    pub fn new(file_path: PathBuf) -> Self {
        Self {
            file_path,
            lazy_frame: None,
            current_df: None,
            mode: AppMode::Normal,
            should_quit: false,
            scroll_offset: 0,
            selected_row: 0,
            selected_col: 0,
            filters: Vec::new(),
            filter_input: String::new(),
            query_input: String::new(),
            query_result: None,
            theme_dark: true,
            show_histogram: false,
            histogram_data: Vec::new(),
            histogram_bins: 20,
            histogram_column: None,
            stats: None,
            error_message: None,
        }
    }

    /// Load data from file using Polars LazyFrame
    pub fn load_data(&mut self) -> anyhow::Result<()> {
        // Load file as LazyFrame (doesn't materialize data yet)
        self.lazy_frame = Some(data::load_lazy_frame(&self.file_path)?);

        // Preload first 1000 rows for display
        // This is efficient - only collects 1000 rows, not the entire file
        if let Some(lf) = &self.lazy_frame {
            self.current_df = Some(data::preview_rows(lf, 1000)?);

            // Compute and cache statistics from preview
            if let Some(df) = &self.current_df {
                self.stats = Some(data::compute_stats(df)?);
            }
        }

        Ok(())
    }

    /// Get current row count
    pub fn row_count(&self) -> usize {
        self.current_df.as_ref().map(|df| df.height()).unwrap_or(0)
    }

    /// Get current column count
    pub fn column_count(&self) -> usize {
        self.current_df.as_ref().map(|df| df.width()).unwrap_or(0)
    }

    /// Clear error message
    pub fn clear_error(&mut self) {
        self.error_message = None;
    }

    /// Set error message
    pub fn set_error(&mut self, msg: String) {
        self.error_message = Some(msg);
    }

    /// Apply all active filters to the LazyFrame
    /// This rebuilds the filtered view and recomputes stats
    pub fn apply_current_filters(&mut self) -> anyhow::Result<()> {
        // Start from original LazyFrame
        let mut filtered_lf = match &self.lazy_frame {
            Some(lf) => lf.clone(),
            None => return Ok(()), // No data loaded
        };

        // Apply each filter sequentially (AND logic)
        for filter_str in &self.filters {
            filtered_lf = crate::filters::parse_and_apply_filter(filtered_lf, filter_str)?;
        }

        // Collect preview (1000 rows)
        self.current_df = Some(data::preview_rows(&filtered_lf, 1000)?);

        // Recompute statistics on filtered data
        if let Some(df) = &self.current_df {
            self.stats = Some(data::compute_stats(df)?);
        }

        // Reset scroll position
        self.selected_row = 0;
        self.scroll_offset = 0;

        Ok(())
    }

    /// Add a filter and apply all filters
    pub fn add_filter(&mut self, filter: String) -> anyhow::Result<()> {
        self.filters.push(filter);
        self.apply_current_filters()?;
        Ok(())
    }

    /// Remove last filter and reapply
    pub fn remove_last_filter(&mut self) -> anyhow::Result<()> {
        self.filters.pop();
        self.apply_current_filters()?;
        Ok(())
    }

    /// Clear all filters
    pub fn clear_filters(&mut self) -> anyhow::Result<()> {
        self.filters.clear();
        self.apply_current_filters()?;
        Ok(())
    }

    /// Get list of numeric column names
    pub fn get_numeric_columns(&self) -> Vec<String> {
        let df = match &self.current_df {
            Some(df) => df,
            None => return Vec::new(),
        };

        df.get_columns()
            .iter()
            .filter(|col| {
                matches!(
                    col.dtype(),
                    polars::prelude::DataType::Int8
                        | polars::prelude::DataType::Int16
                        | polars::prelude::DataType::Int32
                        | polars::prelude::DataType::Int64
                        | polars::prelude::DataType::UInt8
                        | polars::prelude::DataType::UInt16
                        | polars::prelude::DataType::UInt32
                        | polars::prelude::DataType::UInt64
                        | polars::prelude::DataType::Float32
                        | polars::prelude::DataType::Float64
                )
            })
            .map(|col| col.name().to_string())
            .collect()
    }

    /// Toggle histogram display
    pub fn toggle_histogram(&mut self) {
        self.show_histogram = !self.show_histogram;

        // If enabling and no column selected, select first numeric column
        if self.show_histogram && self.histogram_column.is_none() {
            let numeric_cols = self.get_numeric_columns();
            if let Some(first_col) = numeric_cols.first() {
                self.histogram_column = Some(first_col.clone());
                // Update histogram data
                let _ = self.update_histogram();
            }
        }
    }

    /// Update histogram for current column
    pub fn update_histogram(&mut self) -> anyhow::Result<()> {
        let df = match &self.current_df {
            Some(df) => df,
            None => return Ok(()),
        };

        let col_name = match &self.histogram_column {
            Some(name) => name,
            None => return Ok(()),
        };

        self.histogram_data = data::compute_histogram(df, col_name, self.histogram_bins)?;
        Ok(())
    }

    /// Increase histogram bins
    pub fn increase_bins(&mut self) -> anyhow::Result<()> {
        if self.histogram_bins < 100 {
            self.histogram_bins += 5;
            self.update_histogram()?;
        }
        Ok(())
    }

    /// Decrease histogram bins
    pub fn decrease_bins(&mut self) -> anyhow::Result<()> {
        if self.histogram_bins > 5 {
            self.histogram_bins -= 5;
            self.update_histogram()?;
        }
        Ok(())
    }

    /// Cycle to next numeric column for histogram
    pub fn next_histogram_column(&mut self) -> anyhow::Result<()> {
        let numeric_cols = self.get_numeric_columns();
        if numeric_cols.is_empty() {
            return Ok(());
        }

        // Find current index
        let current_idx = self.histogram_column
            .as_ref()
            .and_then(|name| numeric_cols.iter().position(|n| n == name))
            .unwrap_or(0);

        // Move to next (wrap around)
        let next_idx = (current_idx + 1) % numeric_cols.len();
        self.histogram_column = Some(numeric_cols[next_idx].clone());

        self.update_histogram()?;
        Ok(())
    }

    /// Cycle to previous numeric column for histogram
    pub fn prev_histogram_column(&mut self) -> anyhow::Result<()> {
        let numeric_cols = self.get_numeric_columns();
        if numeric_cols.is_empty() {
            return Ok(());
        }

        // Find current index
        let current_idx = self.histogram_column
            .as_ref()
            .and_then(|name| numeric_cols.iter().position(|n| n == name))
            .unwrap_or(0);

        // Move to previous (wrap around)
        let prev_idx = if current_idx == 0 {
            numeric_cols.len() - 1
        } else {
            current_idx - 1
        };
        self.histogram_column = Some(numeric_cols[prev_idx].clone());

        self.update_histogram()?;
        Ok(())
    }

    /// Execute SQL query and store result
    pub fn execute_query(&mut self) -> anyhow::Result<()> {
        // Get LazyFrame (use filtered if there are active filters)
        let lf = match &self.lazy_frame {
            Some(lf) => {
                // Apply filters to LazyFrame
                let mut filtered_lf = lf.clone();
                for filter_str in &self.filters {
                    filtered_lf = crate::filters::parse_and_apply_filter(filtered_lf, filter_str)?;
                }
                filtered_lf
            },
            None => return Ok(()),
        };

        // Execute query
        let result_df = crate::query::execute_sql(&lf, &self.query_input)?;

        // Store result
        self.query_result = Some(result_df);

        Ok(())
    }

    /// Clear query result and return to original data
    pub fn clear_query_result(&mut self) {
        self.query_result = None;
    }

    /// Get the active DataFrame (query result if available, otherwise current_df)
    pub fn get_active_df(&self) -> Option<&DataFrame> {
        self.query_result.as_ref().or(self.current_df.as_ref())
    }

    /// Export current view to CSV file
    /// Exports the active DataFrame (query result if available, otherwise current_df)
    pub fn export_current_view(&self, filename: &str) -> anyhow::Result<()> {
        let df = self.get_active_df()
            .context("No data to export")?;

        let path = std::path::Path::new(filename);
        data::export_to_csv(df, path)?;

        Ok(())
    }
}
