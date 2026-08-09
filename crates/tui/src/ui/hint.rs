use crate::app::{AppContext, AppMode, AppState, FormKind, RightPane};
use ratatui::{Frame, layout::Rect, style::Style, widgets::Paragraph};

pub(super) fn render_hint_bar(frame: &mut Frame, state: &AppState, area: Rect) {
    // If there's a status message, show it instead of normal hints.
    if let Some(ref msg) = state.status_message {
        let color = if msg.starts_with('✓') {
            state.theme.status_done
        } else {
            state.theme.status_overdue
        };
        frame.render_widget(
            Paragraph::new(format!("  {}", msg)).style(Style::default().fg(color)),
            area,
        );
        return;
    }

    match &state.mode {
        AppMode::Browsing => {
            let hint = if state.right_pane == RightPane::Calendar {
                "  h/←/l/→: prev/next day  ·  j/↓/k/↑: prev/next week  ·  Tab: tasks pane  ·  Esc: focus list  ·  q quit"
            } else {
                match &state.context {
                    AppContext::Home => {
                        "  j/↓/k/↑ move  ·  enter open  ·  / search  ·  d delete  ·  a archive  ·  :restore ·  Tab: calendar  ·  q quit"
                    }
                    AppContext::Project { .. } => {
                        "  j/↓/k/↑ move  ·  space toggle  ·  s subtask  ·  d delete  ·  a archive  ·  : command ·  esc back  ·  Tab: calendar  ·  q quit"
                    }
                }
            };
            frame.render_widget(
                Paragraph::new(hint).style(Style::default().fg(state.theme.label)),
                area,
            );
        }
        AppMode::Search { buffer } => {
            let no_match = match &state.context {
                AppContext::Home => state.filtered_projects.is_empty() && !buffer.is_empty(),
                AppContext::Project { .. } => state.filtered_tasks.is_empty() && !buffer.is_empty(),
            };
            let content = if no_match {
                format!(" / {}  —  hit enter to create", buffer)
            } else {
                format!(" / {}", buffer)
            };
            frame.render_widget(
                Paragraph::new(content).style(Style::default().fg(state.theme.secondary_accent)),
                area,
            );
        }
        AppMode::ConfirmPrompt { message, .. } => {
            frame.render_widget(
                Paragraph::new(message.as_str())
                    .style(Style::default().fg(state.theme.status_overdue)),
                area,
            );
        }
        AppMode::Command { buffer, .. } => {
            let content = format!(" :{}", buffer);
            frame.render_widget(
                Paragraph::new(content).style(Style::default().fg(state.theme.secondary_accent)),
                area,
            );
        }
        AppMode::MultiStepForm {
            in_insert_mode,
            kind,
            step,
            ..
        } => {
            let is_due_date_step = match kind {
                FormKind::CreateTask | FormKind::ModifyTask { .. } => *step == 4,
                FormKind::CreateSubtask { .. } | FormKind::ModifySubtask { .. } => *step == 1,
                _ => false,
            };
            let is_recurrence_step = match kind {
                FormKind::CreateTask | FormKind::ModifyTask { .. } => *step == 5,
                _ => false,
            };

            let content = if is_recurrence_step {
                "  [RECURRENCE]  daily (d), weekly (w), biweekly, triweekly, monthly (m), bimonthly, yearly (y)"
            } else if is_due_date_step {
                "  [DUE DATE]  e.g. today, tomorrow, +3 (days), +1w (weeks), mon, 07-04, 15"
            } else if *in_insert_mode {
                "  [INSERT]  Press ESC to finish editing this field"
            } else {
                "  [NORMAL]  j/↓/k/↑: navigate  ·  i: edit field  ·  enter: save  ·  esc: cancel"
            };
            frame.render_widget(
                Paragraph::new(content).style(Style::default().fg(state.theme.secondary_accent)),
                area,
            );
        }
        AppMode::Restore => {
            let hint = "  j/↓/k/↑ move  ·  enter restore  ·  d permanently delete  ·  esc/q back";
            frame.render_widget(
                Paragraph::new(hint).style(Style::default().fg(state.theme.secondary_accent)),
                area,
            );
        }
        AppMode::Archive => {
            let hint = "  j/↓/k/↑ move  ·  enter unarchive  ·  d move to trash  ·  esc/q back";
            frame.render_widget(
                Paragraph::new(hint).style(Style::default().fg(state.theme.secondary_accent)),
                area,
            );
        }
        AppMode::ArchivePrompt { message, .. } => {
            frame.render_widget(
                Paragraph::new(message.as_str())
                    .style(Style::default().fg(state.theme.status_overdue)),
                area,
            );
        }
        AppMode::RestorePurgeConfirm { message, .. } => {
            frame.render_widget(
                Paragraph::new(message.as_str())
                    .style(Style::default().fg(state.theme.status_overdue)),
                area,
            );
        }
    }
}
