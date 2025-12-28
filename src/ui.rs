// UI rendering module
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Row, Table, Paragraph, BarChart, Clear},
    Frame,
};
use crate::app::{App, AppMode};


/// Main render function - orchestrates all UI rendering
pub fn render(f: &mut Frame, app: &App) {
    let chunks = if app.show_histogram {
        // With histogram: Header | Main | Histogram | Status
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),   // Header
                Constraint::Min(0),      // Main content
                Constraint::Length(12),  // Histogram
                Constraint::Length(3),   // Status bar
            ])
            .split(f.area())
    } else {
        // Without histogram: Header | Main | Status
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),  // Header
                Constraint::Min(0),     // Main content
                Constraint::Length(3),  // Status bar
            ])
            .split(f.area())
    };

    render_header(f, app, chunks[0]);

    // Split main area horizontally: 70% table, 30% stats
    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(70),  // Table
            Constraint::Percentage(30),  // Stats
        ])
        .split(chunks[1]);

    render_table(f, app, main_chunks[0]);
    render_stats_panel(f, app, main_chunks[1]);

    // Render histogram if enabled
    if app.show_histogram {
        render_histogram(f, app, chunks[2]);
        render_status(f, app, chunks[3]);
    } else {
        render_status(f, app, chunks[2]);
    }

    // Render mode-specific popups
    match app.mode {
        AppMode::Filter => render_filter_popup(f, app),
        AppMode::Query => render_query_popup(f, app),
        AppMode::Help => render_help_popup(f, app),
        _ => {}
    }
}

/// Render header with file info
fn render_header(f: &mut Frame, app: &App, area: Rect) {
    let filename = app.file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Unknown");

    let row_count = app.row_count();
    let col_count = app.column_count();

    let header_style = if app.theme_dark {
        Style::default().bg(Color::Black).fg(Color::White)
    } else {
        Style::default().bg(Color::White).fg(Color::Black)
    };

    // Build header text with active filters
    let mut spans = vec![
        Span::styled("DataRat v0.1.0", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw(" | "),
        Span::styled(filename, Style::default().fg(Color::Yellow)),
        Span::raw(format!(" ({} rows, {} cols)", row_count, col_count)),
    ];

    // Show active filters count
    if !app.filters.is_empty() {
        spans.push(Span::raw(" | "));
        spans.push(Span::styled(
            format!("Filters: {}", app.filters.len()),
            Style::default().fg(Color::Green).add_modifier(Modifier::BOLD),
        ));
    }

    // Show if query result is active
    if app.query_result.is_some() {
        spans.push(Span::raw(" | "));
        spans.push(Span::styled(
            "Query Result",
            Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD),
        ));
    }

    let header_text = vec![Line::from(spans)];

    let header = Paragraph::new(header_text)
        .block(Block::default().borders(Borders::ALL).title("DataRat").style(header_style));

    f.render_widget(header, area);
}

/// Render main table with data
fn render_table(f: &mut Frame, app: &App, area: Rect) {
    // Use query result if available, otherwise use current_df
    let df = match app.get_active_df() {
        Some(df) => df,
        None => {
            let msg = Paragraph::new("No data loaded")
                .block(Block::default().borders(Borders::ALL).title("Table"));
            f.render_widget(msg, area);
            return;
        }
    };

    // Calculate visible rows (accounting for borders and header)
    let available_height = area.height.saturating_sub(4); // 2 for borders, 1 for header, 1 for spacing
    let visible_rows = available_height as usize;

    // Get column names
    let column_names = df.get_column_names();

    // Build header row
    let header_cells: Vec<Cell> = column_names
        .iter()
        .map(|name| {
            Cell::from(name.to_string())
                .style(Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD))
        })
        .collect();

    let header_row = Row::new(header_cells)
        .height(1)
        .style(Style::default().bg(Color::DarkGray));

    // Calculate pagination
    let total_rows = df.height();
    let start_row = app.scroll_offset;
    let end_row = (start_row + visible_rows).min(total_rows);

    // Build data rows
    let rows: Vec<Row> = (start_row..end_row)
        .map(|row_idx| {
            let cells: Vec<Cell> = column_names
                .iter()
                .enumerate()
                .map(|(col_idx, _col_name)| {
                    // Get value from DataFrame
                    let value = df
                        .column(column_names[col_idx])
                        .ok()
                        .and_then(|series| {
                            // Format value based on type
                            match series.dtype() {
                                polars::prelude::DataType::Int32
                                | polars::prelude::DataType::Int64
                                | polars::prelude::DataType::UInt32
                                | polars::prelude::DataType::UInt64 => {
                                    series.get(row_idx).ok().map(|v| format!("{}", v))
                                }
                                polars::prelude::DataType::Float32
                                | polars::prelude::DataType::Float64 => {
                                    series.get(row_idx).ok().map(|v| {
                                        if let Ok(num) = format!("{}", v).parse::<f64>() {
                                            format!("{:.2}", num)
                                        } else {
                                            format!("{}", v)
                                        }
                                    })
                                }
                                _ => {
                                    series.get(row_idx).ok().map(|v| {
                                        let s = format!("{}", v);
                                        if s.len() > 30 {
                                            format!("{}...", &s[..27])
                                        } else {
                                            s
                                        }
                                    })
                                }
                            }
                        })
                        .unwrap_or_else(|| "null".to_string());

                    Cell::from(value)
                })
                .collect();

            // Highlight selected row
            let style = if row_idx == app.selected_row {
                Style::default()
                    .bg(Color::Blue)
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };

            Row::new(cells).style(style).height(1)
        })
        .collect();

    // Calculate column widths (distribute evenly)
    let num_cols = column_names.len();
    let available_width = area.width.saturating_sub(2); // Account for borders
    let col_width = if num_cols > 0 {
        (available_width / num_cols as u16).max(8) // Minimum 8 chars per column
    } else {
        10
    };

    let widths: Vec<Constraint> = (0..num_cols)
        .map(|_| Constraint::Length(col_width))
        .collect();

    // Build table widget
    let table = Table::new(rows, widths)
        .header(header_row)
        .block(Block::default()
            .borders(Borders::ALL)
            .title(format!("Table (Row {}/{})", app.selected_row + 1, total_rows)));

    f.render_widget(table, area);
}

/// Render status bar with shortcuts and messages
fn render_status(f: &mut Frame, app: &App, area: Rect) {
    let status_text = if let Some(err) = &app.error_message {
        // Show error in red
        vec![Line::from(Span::styled(
            format!("ERROR: {}", err),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        ))]
    } else {
        // Show shortcuts based on mode
        match app.mode {
            AppMode::Normal => {
                if app.show_histogram {
                    // Histogram mode shortcuts
                    vec![Line::from(vec![
                        Span::styled("H", Style::default().fg(Color::Cyan)),
                        Span::raw(" Hide | "),
                        Span::styled("+/-", Style::default().fg(Color::Cyan)),
                        Span::raw(" Bins | "),
                        Span::styled("[]", Style::default().fg(Color::Cyan)),
                        Span::raw(" Column | "),
                        Span::styled("Ctrl+F", Style::default().fg(Color::Cyan)),
                        Span::raw(" Filter | "),
                        Span::styled("Q", Style::default().fg(Color::Cyan)),
                        Span::raw(" Quit"),
                    ])]
                } else {
                    // Normal mode shortcuts
                    vec![Line::from(vec![
                        Span::styled("↑↓", Style::default().fg(Color::Cyan)),
                        Span::raw(" Navigate | "),
                        Span::styled("H", Style::default().fg(Color::Cyan)),
                        Span::raw(" Histogram | "),
                        Span::styled("Ctrl+F", Style::default().fg(Color::Cyan)),
                        Span::raw(" Filter | "),
                        Span::styled("E", Style::default().fg(Color::Cyan)),
                        Span::raw(" Export | "),
                        Span::styled("Q", Style::default().fg(Color::Cyan)),
                        Span::raw(" Quit"),
                    ])]
                }
            }
            AppMode::Filter => vec![Line::from(vec![
                Span::raw("Enter filter (e.g., "),
                Span::styled("age > 30", Style::default().fg(Color::Yellow)),
                Span::raw(") | "),
                Span::styled("Enter", Style::default().fg(Color::Green)),
                Span::raw(" Apply | "),
                Span::styled("ESC", Style::default().fg(Color::Red)),
                Span::raw(" Cancel"),
            ])],
            AppMode::Query => vec![Line::from(vec![
                Span::raw("Enter SQL (e.g., "),
                Span::styled("SELECT * FROM df WHERE age > 30", Style::default().fg(Color::Yellow)),
                Span::raw(") | "),
                Span::styled("Ctrl+Enter", Style::default().fg(Color::Green)),
                Span::raw(" Execute | "),
                Span::styled("ESC", Style::default().fg(Color::Red)),
                Span::raw(" Cancel"),
            ])],
            AppMode::Help => vec![Line::from(vec![
                Span::raw("Press "),
                Span::styled("ESC", Style::default().fg(Color::Yellow)),
                Span::raw(" to close help"),
            ])],
        }
    };

    let status_bar = Paragraph::new(status_text)
        .block(Block::default().borders(Borders::ALL));

    f.render_widget(status_bar, area);
}

/// Render statistics panel on the right side
fn render_stats_panel(f: &mut Frame, app: &App, area: Rect) {
    let stats = match &app.stats {
        Some(s) => s,
        None => {
            let msg = Paragraph::new("No stats available")
                .block(Block::default().borders(Borders::ALL).title("Statistics"));
            f.render_widget(msg, area);
            return;
        }
    };

    // Build header row
    let header_cells = vec![
        Cell::from("Column").style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Cell::from("Type").style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Cell::from("Nulls %").style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Cell::from("Mean").style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
    ];

    let header_row = Row::new(header_cells)
        .height(1)
        .style(Style::default().bg(Color::DarkGray));

    // Build data rows
    let rows: Vec<Row> = stats.iter().map(|stat| {
        let cells = vec![
            Cell::from(stat.col_name.clone()),
            Cell::from(stat.dtype.clone()),
            Cell::from(format!("{:.1}", stat.null_pct)),
            Cell::from(
                stat.mean
                    .map(|m| format!("{:.2}", m))
                    .unwrap_or_else(|| "-".to_string())
            ),
        ];
        Row::new(cells).height(1)
    }).collect();

    // Column widths
    let widths = vec![
        Constraint::Percentage(30),  // Column name
        Constraint::Percentage(25),  // Type
        Constraint::Percentage(20),  // Nulls %
        Constraint::Percentage(25),  // Mean
    ];

    // Build table widget
    let stats_table = Table::new(rows, widths)
        .header(header_row)
        .block(Block::default()
            .borders(Borders::ALL)
            .title("Statistics"));

    f.render_widget(stats_table, area);
}

/// Render filter input popup
fn render_filter_popup(f: &mut Frame, app: &App) {
    // Create centered popup (60% width, 20% height)
    let area = f.area();
    let popup_width = (area.width as f32 * 0.6) as u16;
    let popup_height = 7; // Fixed height for input box

    let popup_x = (area.width.saturating_sub(popup_width)) / 2;
    let popup_y = (area.height.saturating_sub(popup_height)) / 2;

    let popup_area = Rect {
        x: popup_x,
        y: popup_y,
        width: popup_width,
        height: popup_height,
    };

    // Clear the area for the popup
    f.render_widget(Clear, popup_area);

    // Build filter popup content
    let mut text = vec![
        Line::from(Span::styled(
            "Enter Filter Expression:",
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::raw("> "),
            Span::styled(&app.filter_input, Style::default().fg(Color::Green)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Examples: age > 30, country == USA, salary <= 50000",
            Style::default().fg(Color::DarkGray),
        )),
    ];

    // Show active filters
    if !app.filters.is_empty() {
        text.push(Line::from(""));
        text.push(Line::from(Span::styled(
            format!("Active filters ({}): {}", app.filters.len(), app.filters.join(", ")),
            Style::default().fg(Color::Cyan),
        )));
    }

    let popup = Paragraph::new(text)
        .block(Block::default()
            .borders(Borders::ALL)
            .title("Add Filter")
            .border_style(Style::default().fg(Color::Yellow))
            .style(Style::default().bg(Color::Rgb(30, 30, 35))));

    f.render_widget(popup, popup_area);
}

/// Render SQL query input popup
fn render_query_popup(f: &mut Frame, app: &App) {
    // Create centered popup (70% width, 40% height for multi-line)
    let area = f.area();
    let popup_width = (area.width as f32 * 0.7) as u16;
    let popup_height = (area.height as f32 * 0.4) as u16;

    let popup_x = (area.width.saturating_sub(popup_width)) / 2;
    let popup_y = (area.height.saturating_sub(popup_height)) / 2;

    let popup_area = Rect {
        x: popup_x,
        y: popup_y,
        width: popup_width,
        height: popup_height,
    };

    // Clear the area for the popup
    f.render_widget(Clear, popup_area);

    // Build query popup content
    let mut text = vec![
        Line::from(Span::styled(
            "SQL Query Editor:",
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
    ];

    // Show query input (potentially multi-line)
    for line in app.query_input.lines() {
        text.push(Line::from(vec![
            Span::raw("> "),
            Span::styled(line, Style::default().fg(Color::Green)),
        ]));
    }

    // If input is empty, show placeholder
    if app.query_input.is_empty() {
        text.push(Line::from(vec![
            Span::raw("> "),
            Span::styled("", Style::default().fg(Color::Green)),
        ]));
    }

    text.push(Line::from(""));
    text.push(Line::from(Span::styled(
        "Examples:",
        Style::default().fg(Color::Yellow),
    )));
    text.push(Line::from(Span::styled(
        "  SELECT * FROM df WHERE age > 30",
        Style::default().fg(Color::DarkGray),
    )));
    text.push(Line::from(Span::styled(
        "  SELECT country, AVG(salary) FROM df GROUP BY country",
        Style::default().fg(Color::DarkGray),
    )));
    text.push(Line::from(Span::styled(
        "  SELECT * FROM df ORDER BY salary DESC LIMIT 5",
        Style::default().fg(Color::DarkGray),
    )));
    text.push(Line::from(""));
    text.push(Line::from(Span::styled(
        "Note: Table is registered as 'df'",
        Style::default().fg(Color::Yellow),
    )));

    let popup = Paragraph::new(text)
        .block(Block::default()
            .borders(Borders::ALL)
            .title("SQL Query (Ctrl+Enter to execute, Enter for newline)")
            .border_style(Style::default().fg(Color::Cyan))
            .style(Style::default().bg(Color::Rgb(30, 30, 35))));

    f.render_widget(popup, popup_area);
}

/// Render help popup (placeholder)
fn render_help_popup(f: &mut Frame, _app: &App) {
    // Create centered popup (80% width, 80% height)
    let area = f.area();
    let popup_width = (area.width as f32 * 0.8) as u16;
    let popup_height = (area.height as f32 * 0.8) as u16;

    let popup_x = (area.width.saturating_sub(popup_width)) / 2;
    let popup_y = (area.height.saturating_sub(popup_height)) / 2;

    let popup_area = Rect {
        x: popup_x,
        y: popup_y,
        width: popup_width,
        height: popup_height,
    };

    // Clear the area for the popup
    f.render_widget(Clear, popup_area);

    let help_text = vec![
        Line::from(Span::styled("DataRat v0.1.0 - Complete Keyboard Shortcuts", Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))),
        Line::from(""),
        Line::from(Span::styled("═══ NAVIGATION ═══", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Line::from("  ↑/↓ or j/k       Move up/down one row"),
        Line::from("  PgUp/PgDn        Jump 20 rows"),
        Line::from("  Home/End or g/G  First/last row"),
        Line::from(""),
        Line::from(Span::styled("═══ FILTERS (Excel-style) ═══", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Line::from("  Ctrl+F           Add new filter (e.g., age > 30, country == USA)"),
        Line::from("  Backspace        Remove last filter"),
        Line::from("  Ctrl+R           Reset (clear all filters)"),
        Line::from(Span::styled("  Operators: >, <, >=, <=, ==, !=", Style::default().fg(Color::DarkGray))),
        Line::from(""),
        Line::from(Span::styled("═══ HISTOGRAMS ═══", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Line::from("  H                Toggle histogram on/off"),
        Line::from("  + or =           Increase bins (+5, max 100)"),
        Line::from("  -                Decrease bins (-5, min 5)"),
        Line::from("  ]                Next numeric column"),
        Line::from("  [                Previous numeric column"),
        Line::from(""),
        Line::from(Span::styled("═══ SQL QUERIES ═══", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Line::from("  Ctrl+Q           Open SQL query editor"),
        Line::from("  Ctrl+Enter       Execute query (in editor)"),
        Line::from("  Enter            New line (in editor, for multi-line queries)"),
        Line::from("  Ctrl+W           Close query result, return to original data"),
        Line::from(Span::styled("  Table name: 'df' (e.g., SELECT * FROM df WHERE age > 30)", Style::default().fg(Color::DarkGray))),
        Line::from(""),
        Line::from(Span::styled("═══ EXPORT ═══", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Line::from("  E                Export current view to 'datarat_export.csv'"),
        Line::from(Span::styled("  Exports active view (query result, filtered data, or original)", Style::default().fg(Color::DarkGray))),
        Line::from(""),
        Line::from(Span::styled("═══ VISUAL ═══", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Line::from("  Ctrl+T           Toggle theme (dark/light)"),
        Line::from(""),
        Line::from(Span::styled("═══ HELP & EXIT ═══", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Line::from("  F1 or ?          Show this help screen"),
        Line::from("  q or Esc         Quit application"),
        Line::from("  Ctrl+C           Force quit"),
        Line::from(""),
        Line::from(Span::styled("═══════════════════════════════════════════════════", Style::default().fg(Color::DarkGray))),
        Line::from(Span::styled("Press ESC or Enter to close this help", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))),
    ];

    let help = Paragraph::new(help_text)
        .block(Block::default()
            .borders(Borders::ALL)
            .title("Help")
            .border_style(Style::default().fg(Color::Cyan))
            .style(Style::default().bg(Color::Rgb(30, 30, 35))));

    f.render_widget(help, popup_area);
}

/// Render histogram at the bottom of the screen
fn render_histogram(f: &mut Frame, app: &App, area: Rect) {
    if app.histogram_data.is_empty() {
        let msg = Paragraph::new("No histogram data")
            .block(Block::default().borders(Borders::ALL).title("Histogram"));
        f.render_widget(msg, area);
        return;
    }

    // Build title with column name and bin count
    let title = if let Some(col_name) = &app.histogram_column {
        format!("Histogram: {} ({} bins)", col_name, app.histogram_bins)
    } else {
        format!("Histogram ({} bins)", app.histogram_bins)
    };

    // Convert histogram data to format expected by BarChart: Vec<(&str, u64)>
    let bars: Vec<(&str, u64)> = app.histogram_data
        .iter()
        .map(|(label, count)| (label.as_str(), *count))
        .collect();

    // Create BarChart widget
    let barchart = BarChart::default()
        .block(Block::default()
            .borders(Borders::ALL)
            .title(title))
        .data(&bars)
        .bar_width(3)
        .bar_gap(1)
        .bar_style(Style::default().fg(Color::Green))
        .value_style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD));

    f.render_widget(barchart, area);
}
