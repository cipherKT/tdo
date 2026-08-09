use crate::app::{AppMode, AppState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

mod analytics;
mod calendar;
mod header;
mod hint;
mod list;
mod metadata;

pub fn render(frame: &mut Frame, state: &AppState) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .split(frame.area());

    let middle = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(30),
            Constraint::Percentage(40),
            Constraint::Percentage(30),
        ])
        .split(outer[1]);

    let right_panes = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(30), Constraint::Percentage(70)])
        .split(middle[2]);

    header::render_header(frame, state, outer[0]);
    metadata::render_metadata(frame, state, middle[0]);
    list::render_active_list(frame, state, middle[1]);
    analytics::render_analytics(frame, state, right_panes[0]);
    // Bottom-right pane: calendar or pending-today depending on focus.
    if state.right_pane == crate::app::RightPane::Calendar {
        calendar::render_calendar(frame, state, right_panes[1]);
    } else {
        analytics::render_pending_today(frame, state, right_panes[1]);
    }
    hint::render_hint_bar(frame, state, outer[2]);

    if let AppMode::MultiStepForm {
        kind,
        step,
        answers,
        current_input,
        warning,
        in_insert_mode,
        show_save_confirm,
        save_confirm_selected,
        ..
    } = &state.mode
    {
        render_form_modal(
            frame,
            kind,
            *step,
            answers,
            current_input,
            warning,
            *in_insert_mode,
            &state.theme,
        );

        if *show_save_confirm {
            render_save_confirm_popup(frame, *save_confirm_selected, &state.theme);
        }
    }

    if matches!(
        state.mode,
        AppMode::Restore | AppMode::RestorePurgeConfirm { .. }
    ) {
        render_restore_modal(frame, state);
    }

    if matches!(state.mode, AppMode::Archive) {
        render_archive_modal(frame, state);
    }
}

/// Render the interactive archive modal shown in `:archive` view. Lists
/// archived projects, tasks, and standalone subtasks as a flat list.
fn render_archive_modal(frame: &mut Frame, state: &AppState) {
    let theme = &state.theme;
    let width = 76;
    let height = 24;
    let area = centered_rect_fixed(width, height, frame.area());

    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(" archive ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.primary_accent));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();

    if state.archive_items.is_empty() {
        lines.push(Line::from(vec![Span::styled(
            "  No archived items",
            Style::default().fg(theme.label),
        )]));
    } else {
        for (idx, item) in state.archive_items.iter().enumerate() {
            let is_selected = idx == state.archive_selected;
            let prefix = if is_selected { "▶ " } else { "  " };
            let style = if is_selected {
                Style::default()
                    .fg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.label)
            };

            let text = match item {
                engine::ArchivedItem::Project {
                    name, archived_at, ..
                } => format!(
                    "{}Project: '{}' — archived {}",
                    prefix,
                    name,
                    relative_time(*archived_at)
                ),
                engine::ArchivedItem::Task {
                    name,
                    project_name,
                    subtask_count,
                    archived_at,
                    ..
                } => format!(
                    "{}Task: '{}' (proj: {}) — {} subtasks — archived {}",
                    prefix,
                    name,
                    project_name,
                    subtask_count,
                    relative_time(*archived_at)
                ),
                engine::ArchivedItem::Subtask {
                    name,
                    parent_task_name,
                    project_name,
                    archived_at,
                    ..
                } => format!(
                    "{}  ↳ Subtask: '{}' (task: {}, proj: {}) — archived {}",
                    prefix,
                    name,
                    parent_task_name,
                    project_name,
                    relative_time(*archived_at)
                ),
            };

            lines.push(Line::from(vec![Span::styled(text, style)]));
        }
    }

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

/// Human-friendly relative timestamp, e.g. "just now", "3d ago", "2mo ago".
fn relative_time(t: chrono::DateTime<chrono::Utc>) -> String {
    let dur = chrono::Utc::now() - t;
    if dur < chrono::Duration::seconds(60) {
        "just now".to_string()
    } else if dur < chrono::Duration::hours(1) {
        format!("{}m ago", dur.num_minutes())
    } else if dur < chrono::Duration::days(1) {
        format!("{}h ago", dur.num_hours())
    } else if dur < chrono::Duration::days(30) {
        format!("{}d ago", dur.num_days())
    } else if dur < chrono::Duration::days(365) {
        format!("{}mo ago", dur.num_days() / 30)
    } else {
        format!("{}y ago", dur.num_days() / 365)
    }
}

/// Render the interactive restore ("trash") modal shown in `:restore` view.
/// Lists soft-deleted projects and tasks as a flat, selection-highlighted list.
fn render_restore_modal(frame: &mut Frame, state: &AppState) {
    let theme = &state.theme;
    let width = 64;
    let height = 24;
    let area = centered_rect_fixed(width, height, frame.area());

    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(" trash ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.primary_accent));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();

    if state.restore_items.is_empty() {
        lines.push(Line::from(vec![Span::styled(
            "  No deleted items",
            Style::default().fg(theme.label),
        )]));
    } else {
        for (idx, item) in state.restore_items.iter().enumerate() {
            let is_selected = idx == state.restore_selected;
            let prefix = if is_selected { "▶ " } else { "  " };
            let style = if is_selected {
                Style::default()
                    .fg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.label)
            };

            let text = match item {
                engine::DeletedItem::Project { name, .. } => {
                    format!("{}[project] {}", prefix, name)
                }
                engine::DeletedItem::Task {
                    name, project_name, ..
                } => format!("{}[task] {} > {}", prefix, project_name, name),
            };

            lines.push(Line::from(vec![Span::styled(text, style)]));
        }
    }

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn render_save_confirm_popup(frame: &mut Frame, selected: usize, theme: &crate::theme::Theme) {
    let width = 36;
    let height = 6;
    let area = centered_rect_fixed(width, height, frame.area());

    frame.render_widget(Clear, area);

    let block = Block::default()
        .title(" confirmation ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.primary_accent));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines = Vec::new();
    lines.push(Line::from(vec![Span::styled(
        "Save changes?",
        Style::default().add_modifier(Modifier::BOLD),
    )]));
    lines.push(Line::from(""));

    let save_prefix = if selected == 0 { "▶ " } else { "  " };
    let save_style = if selected == 0 {
        Style::default()
            .fg(theme.highlight)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.label)
    };

    let keep_prefix = if selected == 1 { "▶ " } else { "  " };
    let keep_style = if selected == 1 {
        Style::default()
            .fg(theme.highlight)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.label)
    };

    lines.push(Line::from(vec![Span::styled(
        format!("{}{}", save_prefix, "Save"),
        save_style,
    )]));
    lines.push(Line::from(vec![Span::styled(
        format!("{}{}", keep_prefix, "Keep editing"),
        keep_style,
    )]));

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn render_form_modal(
    frame: &mut Frame,
    kind: &crate::app::FormKind,
    step: usize,
    answers: &[String],
    current_input: &str,
    warning: &Option<String>,
    in_insert_mode: bool,
    theme: &crate::theme::Theme,
) {
    let width = 84;
    let area_width = width.min(frame.area().width);
    let inner_width = area_width.saturating_sub(4) as usize;

    let mut lines = Vec::new();

    let heading = match kind {
        crate::app::FormKind::CreateProject => "✦  CREATE NEW PROJECT  ✦".to_string(),
        crate::app::FormKind::CreateTask => "✦  CREATE NEW TASK  ✦".to_string(),
        crate::app::FormKind::CreateSubtask {
            parent_task_name, ..
        } => {
            format!("✦  ADD SUBTASK TO: {}  ✦", parent_task_name)
        }
        crate::app::FormKind::ModifyProject { original_name } => {
            format!("✦  EDIT PROJECT: {}  ✦", original_name)
        }
        crate::app::FormKind::ModifyTask { original_name, .. } => {
            format!("✦  EDIT TASK: {}  ✦", original_name)
        }
        crate::app::FormKind::ModifySubtask { original_name, .. } => {
            format!("✦  EDIT SUBTASK: {}  ✦", original_name)
        }
    };
    lines.push(Line::from(vec![Span::styled(
        heading,
        Style::default()
            .fg(theme.primary_accent)
            .add_modifier(Modifier::BOLD),
    )]));
    lines.push(Line::from("─".repeat(inner_width)));
    lines.push(Line::from(""));

    let total_steps = crate::app::form_total_steps(kind);
    for idx in 0..total_steps {
        let label = crate::app::form_prompt(kind, idx);
        let value = if idx == step && in_insert_mode {
            format!("{}▌", current_input)
        } else {
            answers.get(idx).cloned().unwrap_or_default()
        };

        let is_selected = idx == step;
        let prefix = if is_selected { "▶ " } else { "  " };

        let field_style = if is_selected {
            if in_insert_mode {
                Style::default()
                    .fg(theme.secondary_accent)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(theme.highlight)
                    .add_modifier(Modifier::BOLD)
            }
        } else {
            Style::default().fg(theme.label)
        };

        let val_style = if is_selected && in_insert_mode {
            Style::default().fg(theme.secondary_accent)
        } else {
            Style::default().fg(theme.value)
        };

        let val_width = inner_width.saturating_sub(19);
        let wrapped_val = wrap_text(&value, val_width);

        lines.push(Line::from(vec![
            Span::styled(prefix, field_style),
            Span::styled(format!("{:<15}: ", label), field_style),
            Span::styled(wrapped_val[0].clone(), val_style),
        ]));

        for line in wrapped_val.iter().skip(1) {
            lines.push(Line::from(vec![
                Span::styled(" ".repeat(19), field_style),
                Span::styled(line.clone(), val_style),
            ]));
        }
    }

    lines.push(Line::from(""));

    if let Some(warn) = warning {
        lines.push(Line::from(vec![Span::styled(
            format!(" ⚠️  {}", warn),
            Style::default()
                .fg(theme.status_overdue)
                .add_modifier(Modifier::BOLD),
        )]));
    } else {
        lines.push(Line::from(""));
    }

    lines.push(Line::from("─".repeat(inner_width)));

    let footer_text = if in_insert_mode {
        match (kind, step) {
            (_, 2) => "[Insert]  Esc: accept  ·  Enter tags starting with #, separated by space",
            (crate::app::FormKind::CreateTask | crate::app::FormKind::ModifyTask { .. }, 3) => {
                "[Insert]  Esc: accept  ·  Enter priority (1, 2, or 3)"
            }
            (crate::app::FormKind::CreateTask | crate::app::FormKind::ModifyTask { .. }, 4)
            | (
                crate::app::FormKind::CreateSubtask { .. }
                | crate::app::FormKind::ModifySubtask { .. },
                1,
            ) => "[Insert]  Esc: accept  ·  e.g. today, tomorrow, +3, +1w, mon, 07-04, 15",
            (crate::app::FormKind::CreateTask | crate::app::FormKind::ModifyTask { .. }, 5) => {
                "[Insert]  Esc: accept  ·  daily/d, weekly/w, biweekly, triweekly, monthly/m, bimonthly, yearly/y"
            }
            _ => "[Insert Mode]  Esc: back to normal  ·  Type to edit",
        }
    } else {
        match (kind, step) {
            (crate::app::FormKind::CreateTask | crate::app::FormKind::ModifyTask { .. }, 5) => {
                "[Normal]  i: edit  ·  daily/d, weekly/w, biweekly, triweekly, monthly/m, bimonthly, yearly/y"
            }
            _ => "[Normal Mode]  j/k: navigate  ·  i: edit field  ·  Enter: save  ·  Esc: cancel",
        }
    };
    lines.push(Line::from(vec![Span::styled(
        footer_text,
        Style::default().fg(theme.label).add_modifier(Modifier::DIM),
    )]));

    let height = (lines.len() as u16) + 2;
    let area = centered_rect_fixed(width, height, frame.area());

    frame.render_widget(Clear, area);

    let border_color = if in_insert_mode {
        theme.secondary_accent
    } else {
        theme.border_active
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(border_color));

    frame.render_widget(block, area);

    let inner = Rect {
        x: area.x + 2,
        y: area.y + 1,
        width: area.width.saturating_sub(4),
        height: area.height.saturating_sub(2),
    };

    let paragraph = Paragraph::new(lines);
    frame.render_widget(paragraph, inner);
}

fn centered_rect_fixed(width: u16, height: u16, r: Rect) -> Rect {
    let x = r.x + r.width.saturating_sub(width) / 2;
    let y = r.y + r.height.saturating_sub(height) / 2;
    Rect {
        x,
        y,
        width: width.min(r.width),
        height: height.min(r.height),
    }
}

fn wrap_text(text: &str, max_width: usize) -> Vec<String> {
    if text.is_empty() {
        return vec![String::new()];
    }
    if max_width == 0 {
        return vec![text.to_string()];
    }
    let mut lines = Vec::new();
    let mut current_line = String::new();

    let mut chars = text.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c == '\n' || c == '\r' {
            let _ = chars.next();
            if c == '\r' && chars.peek() == Some(&'\n') {
                let _ = chars.next();
            }
            lines.push(current_line);
            current_line = String::new();
        } else if c.is_whitespace() {
            let mut ws = String::new();
            while let Some(&next_c) = chars.peek() {
                if next_c.is_whitespace() && next_c != '\n' && next_c != '\r' {
                    ws.push(chars.next().unwrap());
                } else {
                    break;
                }
            }
            if current_line.len() + ws.len() <= max_width {
                current_line.push_str(&ws);
            } else {
                lines.push(current_line);
                current_line = ws;
            }
        } else {
            let mut word = String::new();
            while let Some(&next_c) = chars.peek() {
                if !next_c.is_whitespace() {
                    word.push(chars.next().unwrap());
                } else {
                    break;
                }
            }
            if word.len() > max_width {
                if !current_line.is_empty() {
                    lines.push(current_line);
                    current_line = String::new();
                }
                let mut word_chars = word.chars();
                loop {
                    let chunk: String = word_chars.by_ref().take(max_width).collect();
                    if chunk.is_empty() {
                        break;
                    }
                    if chunk.len() == max_width {
                        lines.push(chunk);
                    } else {
                        current_line = chunk;
                    }
                }
            } else if current_line.len() + word.len() <= max_width {
                current_line.push_str(&word);
            } else {
                lines.push(current_line);
                current_line = word;
            }
        }
    }
    if !current_line.is_empty() || lines.is_empty() {
        lines.push(current_line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wrap_text_basic() {
        let text = "hello world";
        let wrapped = wrap_text(text, 7);
        assert_eq!(wrapped, vec!["hello ", "world"]);
    }

    #[test]
    fn test_wrap_text_no_split() {
        let text = "hello";
        let wrapped = wrap_text(text, 10);
        assert_eq!(wrapped, vec!["hello"]);
    }

    #[test]
    fn test_wrap_text_long_word() {
        let text = "supercalifragilistic";
        let wrapped = wrap_text(text, 5);
        assert_eq!(wrapped, vec!["super", "calif", "ragil", "istic"]);
    }

    #[test]
    fn test_wrap_text_newlines() {
        let text = "hello\nworld\r\nnext";
        let wrapped = wrap_text(text, 10);
        assert_eq!(wrapped, vec!["hello", "world", "next"]);
    }

    #[test]
    fn test_wrap_text_spaces() {
        let text = "hello   world  ";
        let wrapped = wrap_text(text, 8);
        assert_eq!(wrapped, vec!["hello   ", "world  "]);
    }
}
