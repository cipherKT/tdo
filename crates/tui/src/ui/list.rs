use crate::app::{AppContext, AppState};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};
use unicode_width::UnicodeWidthChar;

pub(super) fn render_projects_sidebar(frame: &mut Frame, state: &AppState, area: Rect) {
    let is_focused = matches!(state.context, AppContext::Home);
    let border_color = if is_focused {
        state.theme.border_active
    } else {
        state.theme.border_inactive
    };
    let block = Block::default()
        .title(" projects ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let active_project_name = match &state.context {
        AppContext::Project { name, .. } => Some(name.as_str()),
        _ => None,
    };

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut item_starts: Vec<usize> = Vec::new();
    for (display_pos, &real_idx) in state.filtered_projects.iter().enumerate() {
        item_starts.push(lines.len());
        let project = &state.projects[real_idx];
        let is_selected_or_active = if is_focused {
            display_pos == state.selected
        } else {
            active_project_name == Some(project.name.as_str())
        };

        let prefix = if is_focused && is_selected_or_active {
            "▶ "
        } else {
            "  "
        };
        let style = if is_selected_or_active {
            Style::default()
                .fg(state.theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(state.theme.label)
        };

        let item_line = Line::from(vec![Span::styled(
            format!("{}{}", prefix, project.name),
            style,
        )]);
        lines.extend(wrap_styled_line(&item_line, inner.width, 2));
    }

    let scroll = if is_focused {
        compute_scroll(&item_starts, state.selected, lines.len(), inner.height)
    } else {
        0
    };
    let visible: Vec<Line<'static>> = lines
        .into_iter()
        .skip(scroll)
        .take(inner.height as usize)
        .collect();
    frame.render_widget(Paragraph::new(visible), inner);
}

pub(super) fn render_tasks_list(frame: &mut Frame, state: &AppState, area: Rect) {
    let is_focused = matches!(state.context, AppContext::Project { .. });
    let project_name = match &state.context {
        AppContext::Project { name, .. } => name.clone(),
        AppContext::Home => {
            if let Some(&proj_idx) = state.filtered_projects.get(state.selected) {
                state.projects[proj_idx].name.clone()
            } else {
                "none".to_string()
            }
        }
    };

    let border_color = if is_focused {
        state.theme.border_active
    } else {
        state.theme.border_inactive
    };
    let block = Block::default()
        .title(format!(" tasks — {} ", project_name))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border_color));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if state.filtered_tasks.is_empty() {
        return;
    }
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut item_starts: Vec<usize> = Vec::new();
    for (display_pos, &real_idx) in state.filtered_tasks.iter().enumerate() {
        item_starts.push(lines.len());
        let item = &state.tasks[real_idx];
        let is_selected = is_focused && display_pos == state.selected;
        let prefix = if is_selected { "▶ " } else { "  " };
        let style = if is_selected {
            Style::default()
                .fg(state.theme.highlight)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };

        let line = match item {
            crate::app::TaskListItem::Task(task) => {
                let priority_label = match task.priority {
                    1 => Span::styled("P1", Style::default().fg(state.theme.status_overdue)),
                    2 => Span::styled("P2", Style::default().fg(state.theme.status_pending)),
                    3 => Span::styled("P3", Style::default().fg(state.theme.status_done)),
                    _ => Span::styled("P?", Style::default().fg(state.theme.label)),
                };

                let (due_str, due_style) = if task.done {
                    (
                        "✓ Done".to_string(),
                        Style::default().fg(state.theme.status_done),
                    )
                } else {
                    let due_str = match &task.due_date {
                        Some(d) => {
                            let today = chrono::Local::now().date_naive();
                            let diff = (d.date_naive() - today).num_days();
                            if diff < 0 {
                                format!("overdue {}d", diff.abs())
                            } else if diff == 0 {
                                "due today".to_string()
                            } else {
                                format!("due in {}d", diff)
                            }
                        }
                        None => "no due date".to_string(),
                    };
                    (due_str, Style::default().fg(state.theme.label))
                };

                let done_style = if task.done {
                    Style::default()
                        .fg(state.theme.label)
                        .add_modifier(Modifier::CROSSED_OUT)
                } else {
                    style
                };

                let check = if task.done { "[x] " } else { "[ ] " };
                let rec_label = if let Some(ref rec) = task.recurrence {
                    format!(" 🔄 ({})", rec)
                } else {
                    "".to_string()
                };

                Line::from(vec![
                    Span::styled(
                        format!("{}{}{}{}", prefix, check, task.name, rec_label),
                        done_style,
                    ),
                    Span::raw("  "),
                    priority_label,
                    Span::raw("  "),
                    Span::styled(due_str, due_style),
                ])
            }
            crate::app::TaskListItem::Subtask { subtask, .. } => {
                let done_style = if subtask.done {
                    Style::default()
                        .fg(state.theme.label)
                        .add_modifier(Modifier::CROSSED_OUT)
                } else {
                    style
                };

                let check = if subtask.done { "[x] " } else { "[ ] " };

                let (due_str, due_style) = if subtask.done {
                    (
                        "✓ Done".to_string(),
                        Style::default().fg(state.theme.status_done),
                    )
                } else {
                    let due_str = match &subtask.due_date {
                        Some(d) => {
                            let today = chrono::Local::now().date_naive();
                            let diff = (d.date_naive() - today).num_days();
                            if diff < 0 {
                                format!("overdue {}d", diff.abs())
                            } else if diff == 0 {
                                "due today".to_string()
                            } else {
                                format!("due in {}d", diff)
                            }
                        }
                        None => "no due date".to_string(),
                    };
                    (due_str, Style::default().fg(state.theme.label))
                };

                Line::from(vec![
                    Span::styled(
                        format!("{}    {}{}", prefix, check, subtask.name),
                        done_style,
                    ),
                    Span::raw("  "),
                    Span::styled(due_str, due_style),
                ])
            }
        };

        // Continuation lines stay aligned under the name text: tasks begin
        // after "  [ ] " (6 cols), subtasks after the extra 4-space indent.
        let indent = match item {
            crate::app::TaskListItem::Task(_) => 6,
            crate::app::TaskListItem::Subtask { .. } => 10,
        };
        lines.extend(wrap_styled_line(&line, inner.width, indent));
    }

    let scroll = if is_focused {
        compute_scroll(&item_starts, state.selected, lines.len(), inner.height)
    } else {
        0
    };
    let visible: Vec<Line<'static>> = lines
        .into_iter()
        .skip(scroll)
        .take(inner.height as usize)
        .collect();
    frame.render_widget(Paragraph::new(visible), inner);
}

pub(super) fn render_active_list(frame: &mut Frame, state: &AppState, area: Rect) {
    match &state.context {
        AppContext::Home => {
            render_projects_sidebar(frame, state, area);
        }
        AppContext::Project { .. } => {
            render_tasks_list(frame, state, area);
        }
    }
}

/// Compute the vertical scroll offset (in rendered lines) so the selected item
/// stays visible inside a viewport `height` lines tall. Returns the smallest
/// offset that keeps the selected item's first line within `SCROLLOFF` lines of
/// the top of the viewport (or the bottom of the list).
fn compute_scroll(
    item_starts: &[usize],
    selected: usize,
    total_lines: usize,
    height: u16,
) -> usize {
    const SCROLLOFF: usize = 2;
    let height = height as usize;
    if height == 0 {
        return 0;
    }
    let selected_line = item_starts.get(selected).copied().unwrap_or(0);
    let max_scroll = total_lines.saturating_sub(height);
    let target = selected_line.saturating_sub(SCROLLOFF.min(height.saturating_sub(1)));
    target.min(max_scroll)
}

/// A single word together with the style it inherited from its source span.
struct Unit {
    text: String,
    style: Style,
    width: usize,
}

/// Wrapping parameters shared across line-building helpers.
struct WrapCtx<'a> {
    width: usize,
    indent: usize,
    leading_ws: &'a str,
    leading_w: usize,
}

impl WrapCtx<'_> {
    fn available_width(&self, is_first_line: bool) -> usize {
        if is_first_line {
            self.width
        } else {
            self.width.saturating_sub(self.indent).max(1)
        }
    }
}

/// Accumulates the wrapped output: the finished lines plus the line currently
/// being built.
struct LineBuf {
    out: Vec<Line<'static>>,
    cur: Vec<Span<'static>>,
    cur_w: usize,
}

impl LineBuf {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            cur: Vec::new(),
            cur_w: 0,
        }
    }

    fn is_first_line(&self) -> bool {
        self.out.is_empty()
    }

    fn push(&mut self, span: Span<'static>) {
        self.cur.push(span);
    }

    fn flush(&mut self) {
        if !self.cur.is_empty() {
            self.out.push(Line::from(std::mem::take(&mut self.cur)));
            self.cur_w = 0;
        }
    }

    fn finish(mut self) -> Vec<Line<'static>> {
        self.flush();
        self.out
    }
}

/// Wrap a styled line into multiple lines that each fit `max_width` columns.
///
/// The first line reproduces the original text exactly — leading whitespace
/// (the item prefix and the subtask indent) is preserved. Continuation lines
/// are indented by `indent` columns so wrapped text never touches the pane
/// border. Span styles (priority colours, done strike-through, selection
/// highlight) are carried onto the wrapped lines.
fn wrap_styled_line(line: &Line<'_>, max_width: u16, indent: usize) -> Vec<Line<'static>> {
    let width = (max_width as usize).max(1);
    let indent = indent.min(width.saturating_sub(1));

    // Split the line into words, keeping the whitespace run that precedes each
    // word so inter-word spacing (and the leading prefix) survives wrapping.
    let mut units: Vec<Unit> = Vec::new();
    let mut separators: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut style = Style::default();
    let mut word_w = 0usize;
    let mut ws = String::new();

    for span in &line.spans {
        for ch in span.content.chars() {
            if ch.is_whitespace() {
                if !word.is_empty() {
                    units.push(Unit {
                        text: std::mem::take(&mut word),
                        style,
                        width: word_w,
                    });
                    word_w = 0;
                }
                ws.push(ch);
            } else {
                if word.is_empty() {
                    separators.push(std::mem::take(&mut ws));
                    style = span.style;
                }
                word.push(ch);
                word_w += ch.width().unwrap_or(0);
            }
        }
    }
    if !word.is_empty() {
        units.push(Unit {
            text: word,
            style,
            width: word_w,
        });
    }

    if units.is_empty() {
        return vec![Line::from(vec![Span::raw(
            separators.first().cloned().unwrap_or_default(),
        )])];
    }

    let leading_ws = separators.first().map(String::as_str).unwrap_or("");
    let ctx = WrapCtx {
        width,
        indent,
        leading_ws,
        leading_w: text_width(leading_ws),
    };

    let mut buf = LineBuf::new();

    for (i, unit) in units.iter().enumerate() {
        let sep_w = text_width(&separators[i]);
        if !buf.cur.is_empty()
            && buf.cur_w + sep_w + unit.width <= ctx.available_width(buf.is_first_line())
        {
            buf.push(Span::raw(separators[i].clone()));
            buf.cur_w += sep_w;
            buf.push(Span::styled(unit.text.clone(), unit.style));
            buf.cur_w += unit.width;
        } else {
            buf.flush();
            add_word_fresh(&mut buf, unit, &ctx);
        }
    }

    buf.finish()
}

/// Start a fresh line with `unit`, prepending the leading whitespace (first
/// line) or the continuation indent (later lines). Words wider than the
/// available width are hard-split across multiple lines.
fn add_word_fresh(buf: &mut LineBuf, unit: &Unit, ctx: &WrapCtx<'_>) {
    let is_first_line = buf.is_first_line();
    let avail = ctx.available_width(is_first_line);
    if unit.width > avail {
        let chunks = split_word(&unit.text, avail);
        for (ci, chunk) in chunks.iter().enumerate() {
            let first = is_first_line && ci == 0;
            let mut spans: Vec<Span> = Vec::new();
            if first {
                if !ctx.leading_ws.is_empty() {
                    spans.push(Span::styled(ctx.leading_ws.to_string(), unit.style));
                }
            } else if ctx.indent > 0 {
                spans.push(Span::styled(" ".repeat(ctx.indent), unit.style));
            }
            spans.push(Span::styled(chunk.clone(), unit.style));
            buf.out.push(Line::from(spans));
        }
        return;
    }

    if is_first_line {
        if !ctx.leading_ws.is_empty() {
            buf.push(Span::styled(ctx.leading_ws.to_string(), unit.style));
            buf.cur_w += ctx.leading_w;
        }
    } else if ctx.indent > 0 {
        buf.push(Span::styled(" ".repeat(ctx.indent), unit.style));
        buf.cur_w += ctx.indent;
    }
    buf.push(Span::styled(unit.text.clone(), unit.style));
    buf.cur_w += unit.width;
}

/// Break a single long word into chunks, each fitting within `avail` columns.
fn split_word(text: &str, avail: usize) -> Vec<String> {
    let mut chunks: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0usize;
    for ch in text.chars() {
        let cw = ch.width().unwrap_or(0).max(1);
        if !cur.is_empty() && cur_w + cw > avail {
            chunks.push(std::mem::take(&mut cur));
            cur_w = 0;
        }
        cur.push(ch);
        cur_w += cw;
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }
    if chunks.is_empty() {
        chunks.push(text.to_string());
    }
    chunks
}

fn text_width(s: &str) -> usize {
    s.chars().map(|c| c.width().unwrap_or(0)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{AppContext, AppState};
    use engine::Engine;
    use ratatui::{Terminal, backend::TestBackend};

    const LONG_NAME: &str = "This is a deliberately long name that should wrap onto several rows inside the narrow pane";

    fn row_text(buffer: &ratatui::buffer::Buffer, y: u16) -> String {
        (0..buffer.area.width)
            .map(|x| buffer[(x, y)].symbol().chars().next().unwrap_or(' '))
            .collect()
    }

    fn row_of(buffer: &ratatui::buffer::Buffer, needle: &str) -> Option<u16> {
        (0..buffer.area.height).find(|&y| row_text(buffer, y).contains(needle))
    }

    fn enter_project(state: &mut AppState, engine: &Engine, name: &str) {
        let id = engine.get_project_by_name(name).unwrap().id;
        state.context = AppContext::Project {
            name: name.to_string(),
            id,
        };
        crate::app::update_stats(state, engine).unwrap();
    }

    #[test]
    fn test_projects_list_wraps_long_names() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project(LONG_NAME, "desc").unwrap();

        let state = AppState::new(&engine).unwrap();
        assert!(matches!(state.context, AppContext::Home));

        let mut terminal = Terminal::new(TestBackend::new(32, 10)).unwrap();
        let completed = terminal
            .draw(|frame| render_projects_sidebar(frame, &state, frame.area()))
            .unwrap();
        let buffer = completed.buffer;

        let head = row_of(buffer, "This is").unwrap();
        let tail = row_of(buffer, "pane").unwrap();
        // The name must wrap to a later row, not be clipped to a single row.
        assert!(
            tail > head,
            "long project name should wrap, head={head} tail={tail}"
        );
        assert!(tail > 0);
    }

    #[test]
    fn test_tasks_list_wraps_long_task_names() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        engine
            .create_task("proj", LONG_NAME, "d", 1, None, None)
            .unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_project(&mut state, &engine, "proj");

        let mut terminal = Terminal::new(TestBackend::new(32, 10)).unwrap();
        let completed = terminal
            .draw(|frame| render_tasks_list(frame, &state, frame.area()))
            .unwrap();
        let buffer = completed.buffer;

        let head = row_of(buffer, "This is").unwrap();
        let tail = row_of(buffer, "pane").unwrap();
        assert!(
            tail > head,
            "long task name should wrap, head={head} tail={tail}"
        );
        assert!(tail > 0);
    }

    #[test]
    fn test_tasks_list_wraps_long_subtask_names() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        engine
            .create_task("proj", "parent", "d", 1, None, None)
            .unwrap();
        engine
            .create_subtask("proj", "parent", LONG_NAME, None)
            .unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_project(&mut state, &engine, "proj");

        let mut terminal = Terminal::new(TestBackend::new(32, 20)).unwrap();
        let completed = terminal
            .draw(|frame| render_tasks_list(frame, &state, frame.area()))
            .unwrap();
        let buffer = completed.buffer;

        let head = row_of(buffer, "This is").unwrap();
        let tail = row_of(buffer, "pane").unwrap();
        assert!(
            tail > head,
            "long subtask name should wrap, head={head} tail={tail}"
        );
        assert!(tail > 0);
    }

    #[test]
    fn test_task_lines_keep_indentation_and_do_not_touch_border() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        engine
            .create_task("proj", "task1", "d", 1, None, None)
            .unwrap();
        engine
            .create_task("proj", "parent", "d", 1, None, None)
            .unwrap();
        engine
            .create_subtask("proj", "parent", "sub1", None)
            .unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_project(&mut state, &engine, "proj");

        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
        let completed = terminal
            .draw(|frame| render_tasks_list(frame, &state, frame.area()))
            .unwrap();
        let buffer = completed.buffer;

        // Content rows (below the top border). The selected task keeps the
        // "▶ " prefix, and subtasks their extra 4-space indent.
        let task_row = row_of(buffer, "[ ] task1").unwrap();
        let task_text = row_text(buffer, task_row);
        assert!(
            task_text.starts_with("│▶ [ ] task1"),
            "task row: {task_text:?}"
        );

        let sub_row = row_of(buffer, "[ ] sub1").unwrap();
        let sub_text = row_text(buffer, sub_row);
        assert!(
            sub_text.starts_with("│      [ ] sub1"),
            "sub row: {sub_text:?}"
        );
    }

    #[test]
    fn test_short_names_do_not_wrap() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("alpha", "desc").unwrap();

        let state = AppState::new(&engine).unwrap();

        let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
        let completed = terminal
            .draw(|frame| render_projects_sidebar(frame, &state, frame.area()))
            .unwrap();
        let buffer = completed.buffer;

        // The single item sits on the first content row (row 1) only; no
        // continuation rows are produced for a short name.
        assert_eq!(row_of(buffer, "alpha"), Some(1));
        let inner_of = |y: u16| -> String {
            row_text(buffer, y)
                .chars()
                .skip(1)
                .take(buffer.area.width.saturating_sub(2) as usize)
                .collect()
        };
        let content_rows: Vec<u16> = (1..buffer.area.height - 1)
            .filter(|&y| !inner_of(y).trim().is_empty())
            .collect();
        assert_eq!(content_rows, vec![1]);
    }

    #[test]
    fn test_tasks_list_scrolls_to_keep_selection_visible() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        for i in 0..20 {
            engine
                .create_task("proj", &format!("task_{:02}", i), "d", 1, None, None)
                .unwrap();
        }

        let mut state = AppState::new(&engine).unwrap();
        enter_project(&mut state, &engine, "proj");
        state.selected = 19;

        // Viewport is short (8 content rows): the last task must still be
        // visible because the list scrolls to follow the selection.
        let mut terminal = Terminal::new(TestBackend::new(60, 10)).unwrap();
        let completed = terminal
            .draw(|frame| render_tasks_list(frame, &state, frame.area()))
            .unwrap();
        let buffer = completed.buffer;
        assert!(
            row_of(buffer, "task_19").is_some(),
            "selected task should be scrolled into view"
        );
        // The first tasks are scrolled out of view.
        assert!(row_of(buffer, "task_00").is_none());
    }

    #[test]
    fn test_projects_sidebar_scrolls_to_keep_selection_visible() {
        let engine = Engine::open(":memory:").unwrap();
        for i in 0..20 {
            engine
                .create_project(&format!("project_{:02}", i), "desc")
                .unwrap();
        }

        let mut state = AppState::new(&engine).unwrap();
        state.selected = 19;

        let mut terminal = Terminal::new(TestBackend::new(60, 10)).unwrap();
        let completed = terminal
            .draw(|frame| render_projects_sidebar(frame, &state, frame.area()))
            .unwrap();
        let buffer = completed.buffer;
        assert!(
            row_of(buffer, "project_19").is_some(),
            "selected project should be scrolled into view"
        );
        assert!(row_of(buffer, "project_00").is_none());
    }
}
