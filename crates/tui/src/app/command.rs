use crate::app::{AppContext, AppMode, AppState, CommandCompletion, TaskListItem, update_stats};
use engine::Engine;

/// Handle keyboard input while in command mode (`:` prompt).
pub(super) fn handle_command(
    state: &mut AppState,
    key: crossterm::event::KeyEvent,
    engine: &Engine,
) -> anyhow::Result<()> {
    use crossterm::event::KeyCode;

    match key.code {
        KeyCode::Esc => {
            // Cancel command mode, return to browsing.
            state.mode = AppMode::Browsing;
        }
        KeyCode::Enter => {
            // Execute the command.
            execute_command(state, engine)?;
            // Return to browsing after execution (unless we entered a full-screen view).
            if !matches!(state.mode, AppMode::Restore | AppMode::Archive) {
                state.mode = AppMode::Browsing;
            }
        }
        KeyCode::Backspace => {
            if let AppMode::Command {
                buffer, completion, ..
            } = &mut state.mode
            {
                buffer.pop();
                // Invalidate any in-progress completion when the buffer changes.
                *completion = None;
            }
        }
        KeyCode::Tab => {
            // Cycle through completions.
            cycle_completion(state, engine);
        }
        KeyCode::Char(c) => {
            if let AppMode::Command {
                buffer, completion, ..
            } = &mut state.mode
            {
                buffer.push(c);
                // Reset completion when user types.
                *completion = None;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Resolve a typed command prefix to the full command name, if it uniquely
/// (or first) matches one of the known commands. Returns `None` when the
/// prefix doesn't match anything.
fn complete_command(prefix: &str) -> Option<String> {
    const COMMANDS: [&str; 4] = ["archive", "cp", "mv", "restore"];
    COMMANDS
        .iter()
        .find(|c| c.starts_with(prefix))
        .map(|c| c.to_string())
}

/// Cycle through project name completions for the destination argument.
/// The match list is computed once from the typed prefix and reused on
/// subsequent `Tab` presses so cycling actually reaches every match.
fn cycle_completion(state: &mut AppState, engine: &Engine) {
    let AppMode::Command {
        buffer, completion, ..
    } = &mut state.mode
    else {
        return;
    };

    let trimmed = buffer.trim();
    let cmd = trimmed.split(' ').next().unwrap_or("");

    // Command-name completion: a single token that is a prefix of a known
    // command (e.g. "res" -> "restore", "c" -> "cp").
    if !trimmed.contains(' ') {
        if let Some(full) = complete_command(cmd) {
            if completion.is_none() {
                *completion = Some(CommandCompletion {
                    cmd: full.clone(),
                    matches: vec![full.clone()],
                    idx: 0,
                });
            }
            *buffer = full;
        }
        return;
    }

    if cmd != "cp" && cmd != "mv" {
        return;
    }

    // Start a new completion only if we don't already have one in progress.
    if completion.is_none() {
        let partial = trimmed.split_once(' ').map_or("", |(_, rest)| rest).trim();

        let project_names = match engine.project_names() {
            Ok(names) => names,
            Err(_) => return,
        };

        // Exclude the current project from completions.
        let current_project = match &state.context {
            AppContext::Project { name, .. } => Some(name.clone()),
            _ => None,
        };

        let matches: Vec<String> = project_names
            .into_iter()
            .filter(|name| {
                name.to_lowercase().starts_with(&partial.to_lowercase())
                    && current_project.as_ref() != Some(name)
            })
            .collect();

        if matches.is_empty() {
            return;
        }

        *completion = Some(CommandCompletion {
            cmd: cmd.to_string(),
            matches,
            idx: 0,
        });
    }

    let Some(completion) = completion else {
        return;
    };

    let name = completion.matches[completion.idx].clone();
    completion.idx = (completion.idx + 1) % completion.matches.len();
    *buffer = format!("{} {}", cmd, name);
}

/// Parse and execute a command from the buffer.
fn execute_command(state: &mut AppState, engine: &Engine) -> anyhow::Result<()> {
    let buffer = if let AppMode::Command { buffer, .. } = &state.mode {
        buffer.clone()
    } else {
        return Ok(());
    };

    let trimmed = buffer.trim();
    if trimmed.is_empty() {
        return Ok(());
    }

    let parts: Vec<&str> = trimmed.splitn(2, ' ').collect();
    let cmd = parts[0];

    // Handle :restore — no destination argument needed.
    if cmd == "restore" {
        let items = engine.list_deleted_items()?;
        if items.is_empty() {
            state.status_message = Some("No deleted items to restore".to_string());
            return Ok(());
        }
        state.restore_items = items;
        state.restore_selected = 0;
        state.mode = AppMode::Restore;
        return Ok(());
    }

    // Handle :archive — no destination argument needed.
    if cmd == "archive" {
        let items = engine.list_archived_items()?;
        if items.is_empty() {
            state.status_message = Some("No archived items".to_string());
            return Ok(());
        }
        state.archive_items = items;
        state.archive_selected = 0;
        state.mode = AppMode::Archive;
        return Ok(());
    }

    let dest_project = if parts.len() == 2 {
        parts[1].trim()
    } else {
        state.status_message = Some("✗ Missing destination project".to_string());
        return Ok(());
    };

    if dest_project.is_empty() {
        state.status_message = Some("✗ Missing destination project".to_string());
        return Ok(());
    }

    // Get the selected task (or parent task if subtask is selected).
    let task_id = match get_selected_task_id(state) {
        Some(id) => id,
        None => {
            state.status_message = Some("✗ No task selected".to_string());
            return Ok(());
        }
    };

    let task_name = match get_selected_task_name(state) {
        Some(name) => name,
        None => {
            state.status_message = Some("✗ No task selected".to_string());
            return Ok(());
        }
    };

    match cmd {
        "cp" => match engine.copy_task_to_project(task_id, dest_project) {
            Ok(_) => {
                state.status_message =
                    Some(format!("✓ Copied '{}' to '{}'", task_name, dest_project));
                update_stats(state, engine)?;
            }
            Err(e) => {
                state.status_message = Some(format!("✗ {}", e));
            }
        },
        "mv" => {
            let dest_name = dest_project.to_string();
            match engine.move_task_to_project(task_id, &dest_name) {
                Ok(_) => {
                    state.status_message =
                        Some(format!("✓ Moved '{}' to '{}'", task_name, dest_name));
                    // Navigate to the destination project.
                    if let Ok(dest_proj) = engine.get_project_by_name(&dest_name) {
                        state.context = AppContext::Project {
                            name: dest_proj.name.clone(),
                            id: dest_proj.id,
                        };
                        state.selected = 0;
                        update_stats(state, engine)?;
                    }
                }
                Err(e) => {
                    state.status_message = Some(format!("✗ {}", e));
                }
            }
        }
        _ => {
            state.status_message = Some(format!("✗ Unknown command: {}", cmd));
        }
    }

    Ok(())
}

/// Get the task ID for the selected item. If a subtask is selected, returns
/// the parent task's ID.
fn get_selected_task_id(state: &AppState) -> Option<i64> {
    let item = state.tasks.get(state.selected)?;
    match item {
        TaskListItem::Task(task) => Some(task.id),
        TaskListItem::Subtask { subtask, .. } => Some(subtask.task_id),
    }
}

/// Get the task name for the selected item. If a subtask is selected, returns
/// the parent task's name.
fn get_selected_task_name(state: &AppState) -> Option<String> {
    let item = state.tasks.get(state.selected)?;
    match item {
        TaskListItem::Task(task) => Some(task.name.clone()),
        TaskListItem::Subtask {
            parent_task_name, ..
        } => Some(parent_task_name.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::handle_key;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn make_key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn enter_project(state: &mut AppState, index: usize, engine: &Engine) {
        for _ in 0..index {
            handle_key(state, make_key(KeyCode::Char('j')), engine).unwrap();
        }
        handle_key(state, make_key(KeyCode::Enter), engine).unwrap();
        assert!(matches!(state.context, AppContext::Project { .. }));
    }

    fn enter_command_mode(state: &mut AppState, engine: &Engine) {
        handle_key(state, make_key(KeyCode::Char(':')), engine).unwrap();
        assert!(matches!(state.mode, AppMode::Command { .. }));
    }

    fn assert_buffer(state: &AppState, expected: &str) {
        if let AppMode::Command { buffer, .. } = &state.mode {
            assert_eq!(buffer, expected);
        } else {
            panic!("expected command mode");
        }
    }

    #[test]
    fn test_command_completion_cycles() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("alpha", "d").unwrap();
        engine.create_project("alpine", "d").unwrap();
        engine.create_project("beta", "d").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_project(&mut state, 2, &engine); // "beta"
        enter_command_mode(&mut state, &engine);

        for c in "cp a".chars() {
            handle_key(&mut state, make_key(KeyCode::Char(c)), &engine).unwrap();
        }

        // Tab cycles through every match, then wraps around.
        handle_key(&mut state, make_key(KeyCode::Tab), &engine).unwrap();
        assert_buffer(&state, "cp alpha");
        handle_key(&mut state, make_key(KeyCode::Tab), &engine).unwrap();
        assert_buffer(&state, "cp alpine");
        handle_key(&mut state, make_key(KeyCode::Tab), &engine).unwrap();
        assert_buffer(&state, "cp alpha");
    }

    #[test]
    fn test_command_completion_excludes_current_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj_a", "d").unwrap();
        engine.create_project("proj_b", "d").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_project(&mut state, 0, &engine); // "proj_a"

        if let AppContext::Project { name, .. } = &state.context {
            assert_eq!(name, "proj_a");
        } else {
            panic!("expected project context");
        }

        enter_command_mode(&mut state, &engine);
        for c in "mv proj".chars() {
            handle_key(&mut state, make_key(KeyCode::Char(c)), &engine).unwrap();
        }

        handle_key(&mut state, make_key(KeyCode::Tab), &engine).unwrap();
        assert_buffer(&state, "mv proj_b");
    }

    #[test]
    fn test_command_completion_restarts_after_typing() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("alpha", "d").unwrap();
        engine.create_project("alpine", "d").unwrap();
        engine.create_project("beta", "d").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_project(&mut state, 2, &engine); // "beta"
        enter_command_mode(&mut state, &engine);

        for c in "cp a".chars() {
            handle_key(&mut state, make_key(KeyCode::Char(c)), &engine).unwrap();
        }
        handle_key(&mut state, make_key(KeyCode::Tab), &engine).unwrap();
        assert_buffer(&state, "cp alpha");

        // Typing more characters restarts the cycle from the new prefix.
        handle_key(&mut state, make_key(KeyCode::Char('l')), &engine).unwrap();
        assert_buffer(&state, "cp alphal");

        handle_key(&mut state, make_key(KeyCode::Tab), &engine).unwrap();
        assert_buffer(&state, "cp alphal");
    }

    #[test]
    fn test_command_name_completion_resolves_prefix() {
        let engine = Engine::open(":memory:").unwrap();
        let mut state = AppState::new(&engine).unwrap();
        enter_command_mode(&mut state, &engine);

        // "res" + Tab completes to "restore".
        for c in "res".chars() {
            handle_key(&mut state, make_key(KeyCode::Char(c)), &engine).unwrap();
        }
        handle_key(&mut state, make_key(KeyCode::Tab), &engine).unwrap();
        assert_buffer(&state, "restore");

        // A full command name is left untouched.
        handle_key(&mut state, make_key(KeyCode::Backspace), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Backspace), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Backspace), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Backspace), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Backspace), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Backspace), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Backspace), &engine).unwrap();
        for c in "restore".chars() {
            handle_key(&mut state, make_key(KeyCode::Char(c)), &engine).unwrap();
        }
        handle_key(&mut state, make_key(KeyCode::Tab), &engine).unwrap();
        assert_buffer(&state, "restore");
    }

    #[test]
    fn test_command_name_completion_does_not_touch_dest_args() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("alpha", "d").unwrap();
        engine.create_project("beta", "d").unwrap();
        let mut state = AppState::new(&engine).unwrap();
        enter_project(&mut state, 0, &engine); // "alpha"
        enter_command_mode(&mut state, &engine);

        // Once a destination arg is present, project completion kicks in
        // and the command name is not re-completed.
        for c in "cp bet".chars() {
            handle_key(&mut state, make_key(KeyCode::Char(c)), &engine).unwrap();
        }
        handle_key(&mut state, make_key(KeyCode::Tab), &engine).unwrap();
        assert_buffer(&state, "cp beta");
    }
}
