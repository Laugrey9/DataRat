// Event handling module
use crossterm::event::{self, Event, KeyCode, KeyModifiers};
use crate::app::{App, AppMode};
use anyhow::Result;

/// Main event handler - polls for events and dispatches to mode-specific handlers
pub fn handle_events(app: &mut App) -> Result<()> {
    // Poll with 100ms timeout
    if event::poll(std::time::Duration::from_millis(100))? {
        if let Event::Key(key) = event::read()? {
            // IMPORTANT: Only process key press events, not key release
            // This prevents double-triggering (key down + key up)
            if key.kind != event::KeyEventKind::Press {
                return Ok(());
            }

            // Global shortcuts (work in all modes)
            match key.code {
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    // Ctrl+C - force quit
                    app.should_quit = true;
                    return Ok(());
                }
                _ => {}
            }

            // Mode-specific handling
            match app.mode {
                AppMode::Normal => handle_normal_mode(app, key),
                AppMode::Help => handle_help_mode(app, key),
                AppMode::Filter => handle_filter_mode(app, key),
                AppMode::Query => handle_query_mode(app, key),
            }
        }
    }

    Ok(())
}

/// Handle events in Normal mode (table navigation)
fn handle_normal_mode(app: &mut App, key: event::KeyEvent) {
    let total_rows = app.row_count();
    if total_rows == 0 {
        return; // No data to navigate
    }

    match key.code {
        // Ctrl+Q - Query mode (Phase 7) - must come BEFORE plain 'q'
        KeyCode::Char('q') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.mode = AppMode::Query;
        }

        // Quit - plain q or Esc (no modifiers)
        KeyCode::Char('q') | KeyCode::Esc => {
            app.should_quit = true;
        }

        // Navigation - Down
        KeyCode::Down | KeyCode::Char('j') => {
            if app.selected_row < total_rows.saturating_sub(1) {
                app.selected_row += 1;

                // Auto-scroll down if selection goes off-screen
                // Assuming ~20 visible rows (will be dynamic in future)
                let visible_rows = 20;
                if app.selected_row >= app.scroll_offset + visible_rows {
                    app.scroll_offset = app.selected_row.saturating_sub(visible_rows - 1);
                }
            }
        }

        // Navigation - Up
        KeyCode::Up | KeyCode::Char('k') => {
            if app.selected_row > 0 {
                app.selected_row -= 1;

                // Auto-scroll up if selection goes off-screen
                if app.selected_row < app.scroll_offset {
                    app.scroll_offset = app.selected_row;
                }
            }
        }

        // Navigation - Page Down
        KeyCode::PageDown => {
            let jump = 20;
            app.selected_row = (app.selected_row + jump).min(total_rows.saturating_sub(1));

            // Adjust scroll to keep selection visible
            let visible_rows = 20;
            if app.selected_row >= app.scroll_offset + visible_rows {
                app.scroll_offset = app.selected_row.saturating_sub(visible_rows - 1);
            }
        }

        // Navigation - Page Up
        KeyCode::PageUp => {
            let jump = 20;
            app.selected_row = app.selected_row.saturating_sub(jump);

            // Adjust scroll to keep selection visible
            if app.selected_row < app.scroll_offset {
                app.scroll_offset = app.selected_row;
            }
        }

        // Navigation - Home (first row)
        KeyCode::Home | KeyCode::Char('g') => {
            app.selected_row = 0;
            app.scroll_offset = 0;
        }

        // Navigation - End (last row)
        KeyCode::End | KeyCode::Char('G') => {
            app.selected_row = total_rows.saturating_sub(1);

            // Scroll to show last page
            let visible_rows = 20;
            app.scroll_offset = total_rows.saturating_sub(visible_rows).max(0);
        }

        // Theme toggle
        KeyCode::Char('t') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.theme_dark = !app.theme_dark;
        }

        // Help
        KeyCode::F(1) | KeyCode::Char('?') => {
            app.mode = AppMode::Help;
        }

        // Filter mode
        KeyCode::Char('f') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            // Ctrl+F - Enter filter mode
            app.filter_input.clear();
            app.mode = AppMode::Filter;
        }

        // Filter management
        KeyCode::Backspace => {
            // Backspace - Remove last filter
            if let Err(e) = app.remove_last_filter() {
                app.set_error(format!("Error removing filter: {}", e));
            }
        }

        KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            // Ctrl+R - Clear all filters (reset)
            if let Err(e) = app.clear_filters() {
                app.set_error(format!("Error clearing filters: {}", e));
            } else {
                app.clear_error();
            }
        }

        // Histogram controls
        KeyCode::Char('h') => {
            // 'h' - Toggle histogram
            app.toggle_histogram();
        }

        KeyCode::Char('+') | KeyCode::Char('=') => {
            // '+' or '=' - Increase bins
            if app.show_histogram {
                if let Err(e) = app.increase_bins() {
                    app.set_error(format!("Error increasing bins: {}", e));
                }
            }
        }

        KeyCode::Char('-') => {
            // '-' - Decrease bins
            if app.show_histogram {
                if let Err(e) = app.decrease_bins() {
                    app.set_error(format!("Error decreasing bins: {}", e));
                }
            }
        }

        KeyCode::Char('[') => {
            // '[' - Previous column
            if app.show_histogram {
                if let Err(e) = app.prev_histogram_column() {
                    app.set_error(format!("Error changing column: {}", e));
                }
            }
        }

        KeyCode::Char(']') => {
            // ']' - Next column
            if app.show_histogram {
                if let Err(e) = app.next_histogram_column() {
                    app.set_error(format!("Error changing column: {}", e));
                }
            }
        }

        KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            // Ctrl+W - Close query result, return to original data
            app.clear_query_result();
        }

        KeyCode::Char('e') => {
            // 'e' - Export current view to CSV
            let filename = "datarat_export.csv";
            match app.export_current_view(filename) {
                Ok(_) => {
                    app.set_error(format!("✓ Exported to {}", filename));
                    // Note: This is actually a success message, not an error
                    // But we use error_message field for temporary notifications
                }
                Err(e) => {
                    app.set_error(format!("Export error: {}", e));
                }
            }
        }

        _ => {
            // Ignore other keys
        }
    }
}

/// Handle events in Help mode
fn handle_help_mode(app: &mut App, key: event::KeyEvent) {
    match key.code {
        // Any of these keys exit help
        KeyCode::Esc | KeyCode::Char('q') | KeyCode::F(1) | KeyCode::Enter => {
            app.mode = AppMode::Normal;
        }
        _ => {
            // Ignore other keys in help mode
        }
    }
}

/// Handle events in Filter mode
fn handle_filter_mode(app: &mut App, key: event::KeyEvent) {
    match key.code {
        KeyCode::Esc => {
            // Cancel filter
            app.filter_input.clear();
            app.mode = AppMode::Normal;
        }
        KeyCode::Enter => {
            // Apply filter
            if !app.filter_input.is_empty() {
                let filter = app.filter_input.clone();

                // Try to add filter
                if let Err(e) = app.add_filter(filter) {
                    // Show error message
                    app.set_error(format!("Filter error: {}", e));
                } else {
                    // Success - clear error if any
                    app.clear_error();
                }

                // Clear input and return to normal mode
                app.filter_input.clear();
            }
            app.mode = AppMode::Normal;
        }
        KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            // Add character to filter input
            app.filter_input.push(c);
        }
        KeyCode::Backspace => {
            // Remove last character
            app.filter_input.pop();
        }
        _ => {}
    }
}

/// Handle events in Query mode
fn handle_query_mode(app: &mut App, key: event::KeyEvent) {
    match key.code {
        KeyCode::Esc => {
            // Cancel query
            app.query_input.clear();
            app.mode = AppMode::Normal;
        }
        KeyCode::Enter if key.modifiers.contains(KeyModifiers::CONTROL) => {
            // Ctrl+Enter - Execute query
            if !app.query_input.is_empty() {
                if let Err(e) = app.execute_query() {
                    // Show error message
                    app.set_error(format!("SQL error: {}", e));
                } else {
                    // Success - clear error if any
                    app.clear_error();
                    // Clear input
                    app.query_input.clear();
                }
            }
            app.mode = AppMode::Normal;
        }
        KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            // Add character to query input (ignore Ctrl+X combinations)
            app.query_input.push(c);
        }
        KeyCode::Backspace => {
            // Remove last character
            app.query_input.pop();
        }
        KeyCode::Enter => {
            // Plain Enter - add newline for multi-line queries
            app.query_input.push('\n');
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_navigation_down() {
        let mut app = App::new(PathBuf::from("test.csv"));
        // Simulate having 100 rows loaded
        app.selected_row = 0;

        let key = event::KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        handle_normal_mode(&mut app, key);

        // Should not move since row_count() is 0 (no data loaded)
        // In real scenario with data, selected_row would increment
    }

    #[test]
    fn test_quit() {
        let mut app = App::new(PathBuf::from("test.csv"));

        let key = event::KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE);
        handle_normal_mode(&mut app, key);

        assert!(app.should_quit);
    }

    #[test]
    fn test_theme_toggle() {
        let mut app = App::new(PathBuf::from("test.csv"));
        let initial_theme = app.theme_dark;

        let key = event::KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL);
        handle_normal_mode(&mut app, key);

        assert_eq!(app.theme_dark, !initial_theme);
    }
}
