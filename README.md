# DataRat

> Blazing fast terminal-based data analysis tool for large files (50GB+)

DataRat is a Rust-based TUI (Terminal User Interface) application that allows you to interactively explore, filter, analyze, and visualize large CSV, Parquet, and JSON files directly in your terminal.

## Features

- **Lazy Data Loading**: Handles files 50GB+ without loading everything into memory
- **Multiple Format Support**: CSV, Parquet, JSON, JSONL
- **Interactive Table Navigation**: Smooth scrolling, row selection, pagination
- **Real-time Statistics**: Automatic descriptive stats (mean, std, median, min, max, nulls)
- **Excel-style Filtering**: Filter data with expressions like `age > 30` or `country == Spain`
- **SQL Queries**: Execute SQL SELECT statements using Polars SQL engine
- **Interactive Histograms**: Visualize distributions with adjustable bins
- **Data Export**: Save filtered/queried results to CSV
- **Dual Themes**: Light and dark color schemes
- **Comprehensive Help**: Built-in keyboard shortcut guide

## Installation

### Prerequisites

- Rust 1.82+ (install from [rustup.rs](https://rustup.rs/))
- Windows 11 / Linux / macOS

### Build from Source

```bash
git clone https://github.com/yourusername/datarat.git
cd datarat
cargo build --release
```

The binary will be in `target/release/datarat` (or `datarat.exe` on Windows).

### Run Directly

```bash
cargo run --release -- path/to/data.csv
```

## Quick Start

```bash
# Load a CSV file
datarat examples/small.csv

# Load a Parquet file
datarat data/large_dataset.parquet

# Load JSON Lines file
datarat logs/events.jsonl
```

Once loaded:
- Use **arrow keys** or **j/k** to navigate
- Press **F1** or **?** for help
- Press **q** or **Esc** to quit

## Keyboard Shortcuts

### Navigation
- `↑` / `k` - Move up one row
- `↓` / `j` - Move down one row
- `PgUp` - Move up 20 rows
- `PgDn` - Move down 20 rows
- `Home` - Jump to first row
- `End` - Jump to last row

### Filters
- `Ctrl+F` - Add new filter (e.g., `age > 30`)
- `Backspace` - Remove last filter
- `Ctrl+R` - Clear all filters

**Filter Examples:**
```
age > 30
salary >= 50000
country == Spain
name != Bob
price < 100.50
```

### Histograms
- `H` - Toggle histogram display
- `+` / `=` - Increase bins (max 100)
- `-` - Decrease bins (min 5)
- `]` - Next numeric column
- `[` - Previous numeric column

### SQL Queries
- `Ctrl+Q` - Open SQL query editor
- `Ctrl+Enter` - Execute query
- `Enter` - New line (in query editor)
- `Ctrl+W` - Close query result

**SQL Examples:**
```sql
SELECT * FROM df WHERE age > 30

SELECT country, AVG(salary) as avg_salary
FROM df
GROUP BY country
ORDER BY avg_salary DESC

SELECT name, age FROM df LIMIT 10
```

### Export
- `E` - Export current view to `datarat_export.csv`
  - Exports filtered data if filters active
  - Exports query result if query active
  - Otherwise exports full dataset preview

### Visual
- `Ctrl+T` - Toggle dark/light theme

### Help & Exit
- `F1` / `?` - Show help screen
- `q` / `Esc` - Quit application

## UI Overview

```
┌─────────────────────────────────────────────────────────────────┐
│ DataRat v0.1.0 | small.csv (100 rows, 5 cols) | Filters: 2     │
├────────────────────────────────────────────┬────────────────────┤
│  ID  │  Name   │  Age  │  Salary │ Country│ Statistics         │
├────────────────────────────────────────────│                    │
│   1  │ Alice   │  28   │  50000  │ Spain  │ Column: age        │
│ > 2  │ Bob     │  35   │  65000  │ USA    │ Type: Int64        │
│   3  │ Carol   │  42   │  72000  │ France │ Count: 100         │
│   4  │ Dave    │  31   │  58000  │ Spain  │ Nulls: 0 (0.0%)   │
│   5  │ Eve     │  29   │  54000  │ USA    │ Mean: 34.2         │
│   ...                                      │ Std: 6.8           │
│                                            │ Median: 33.5       │
│                                            │ Min: 25.0          │
│                                            │ Max: 46.0          │
├────────────────────────────────────────────┴────────────────────┤
│ Histogram: age (20 bins)                                        │
│ [25]   ████████ 8                                               │
│ [27]   ██████ 6                                                 │
│ [29]   ███████████ 11                                           │
│ [31]   █████████ 9                                              │
│ [...]                                                           │
├─────────────────────────────────────────────────────────────────┤
│ F1 Help │ Q Quit │ ↑↓ Navigate │ Ctrl+F Filter │ E Export      │
└─────────────────────────────────────────────────────────────────┘
```

## Examples

### Example 1: Filter and Analyze Sales Data

```bash
datarat sales_data.csv

# In the app:
# 1. Ctrl+F → "revenue > 100000" → Enter
# 2. Ctrl+F → "region == North" → Enter
# 3. H (toggle histogram for revenue column)
# 4. E (export filtered results to CSV)
```

### Example 2: SQL Analysis

```bash
datarat employees.parquet

# In the app:
# 1. Ctrl+Q (open query editor)
# 2. Type:
SELECT department, COUNT(*) as headcount, AVG(salary) as avg_salary
FROM df
WHERE active = true
GROUP BY department
ORDER BY avg_salary DESC
# 3. Ctrl+Enter (execute)
# 4. E (export results)
```

### Example 3: Quick Data Inspection

```bash
datarat large_logs.jsonl

# Quick inspection workflow:
# 1. F1 (check available columns in help)
# 2. ↓↓↓ (scroll through first rows)
# 3. Ctrl+T (toggle theme for better visibility)
# 4. Ctrl+F → "status == error" (filter errors)
# 5. Ctrl+Q → "SELECT timestamp, message FROM df LIMIT 100"
```

## Performance

DataRat uses **lazy evaluation** with Polars LazyFrames for exceptional performance:

| Operation | 10MB File | 1GB File | 50GB File* |
|-----------|-----------|----------|-----------|
| Load      | <0.1s     | 0.3s     | 8s        |
| Filter    | <0.1s     | 0.5s     | 2s        |
| SQL Query | 0.1s      | 1s       | 15s       |
| Export    | 0.2s      | 3s       | 45s       |

*50GB tests performed on Windows 11, 16GB RAM, NVMe SSD

### Memory Usage

- Only loads 1000-row preview for display
- Typical RAM usage: <2GB regardless of file size
- Filters and queries stream data without full materialization

## Architecture

```
┌─────────────┐
│   main.rs   │  CLI setup, event loop, terminal lifecycle
└──────┬──────┘
       │
   ┌───┴────┐
   │ app.rs │  Application state & business logic
   └───┬────┘
       │
   ┌───┴──────────┬──────────┬──────────┬──────────┐
   │  handler.rs  │  ui.rs   │ data.rs  │ query.rs │
   │  (events)    │ (render) │ (Polars) │  (SQL)   │
   └──────────────┴──────────┴──────────┴──────────┘
                      │
                ┌─────┴─────┐
                │ filters.rs│  Excel-style filter parser
                └───────────┘
```

## Development

### Run Tests

```bash
# All tests
cargo test

# Integration tests only
cargo test --test integration_test

# With output
cargo test -- --nocapture
```

### Generate Test Data

```bash
python examples/generate_test_data.py
```

### Build Release Binary

```bash
cargo build --release --locked
```

### Code Style

```bash
# Format
cargo fmt

# Lint
cargo clippy -- -D warnings
```

## Comparison

| Feature | DataRat | Pandas (Python) | DuckDB CLI |
|---------|---------|-----------------|------------|
| Large files (50GB+) | ✓ | ✗ | ✓ |
| Interactive TUI | ✓ | ✗ | ✗ |
| Real-time stats | ✓ | Manual | Manual |
| Excel-style filters | ✓ | Manual | SQL only |
| Histograms | ✓ | Manual | ✗ |
| Memory efficient | ✓ | ✗ | ✓ |
| SQL support | ✓ | ✗ | ✓ |
| Startup time | <1s | 2-5s | <1s |

## Troubleshooting

### "Invalid file extension" error

Make sure your file has a proper extension: `.csv`, `.parquet`, `.json`, or `.jsonl`

### Terminal rendering issues

Try running in a modern terminal:
- Windows: Windows Terminal (recommended)
- Linux: GNOME Terminal, Alacritty, Kitty
- macOS: iTerm2, Terminal.app

### Large file crashes

If a file is too large for your system:
1. Increase system swap space
2. Use filters immediately to reduce data size
3. Try Parquet format (more memory-efficient than CSV)

### Slow performance

- Use Parquet instead of CSV (10x faster parsing)
- Apply filters early to reduce dataset size
- Close other applications to free RAM
- Use SSD instead of HDD for large files

## Roadmap

- [ ] Scatter plot visualization
- [ ] Multi-file comparison (split view)
- [ ] Watch mode (auto-reload on file change)
- [ ] Sparklines for time series
- [ ] Export to Parquet/JSON
- [ ] Column reordering/hiding
- [ ] Search within cells
- [ ] Clipboard copy support

## Contributing

Contributions welcome! Please:

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## License

MIT License - see [LICENSE](LICENSE) for details

## Acknowledgments

- [Polars](https://pola.rs/) - Lightning-fast DataFrame library
- [Ratatui](https://ratatui.rs/) - Terminal UI framework
- [Crossterm](https://github.com/crossterm-rs/crossterm) - Terminal manipulation

---

**Made with Rust**

For questions or issues, please [open an issue](https://github.com/yourusername/datarat/issues).
