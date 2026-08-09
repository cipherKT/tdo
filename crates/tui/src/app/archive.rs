use crate::app::{AppMode, AppState, ArchiveTarget, update_stats};
use engine::Engine;

/// Handle keyboard input while in archive mode (`:archive` view).
pub(super) fn handle_archive(
    state: &mut AppState,
    key: crossterm::event::KeyEvent,
    engine: &Engine,
) -> anyhow::Result<()> {
    use crossterm::event::KeyCode;

    match key.code {
        KeyCode::Char('j') | KeyCode::Down => {
            if !state.archive_items.is_empty() {
                state.archive_selected = (state.archive_selected + 1) % state.archive_items.len();
            }
        }
        KeyCode::Char('k') | KeyCode::Up => {
            if !state.archive_items.is_empty() {
                state.archive_selected = state.archive_selected.saturating_sub(1);
            }
        }
        KeyCode::Enter => {
            // Unarchive the selected item.
            if let Some(item) = state.archive_items.get(state.archive_selected) {
                let result = match item {
                    engine::ArchivedItem::Project { id, .. } => engine.unarchive_project(*id),
                    engine::ArchivedItem::Task { id, .. } => engine.unarchive_task(*id),
                    engine::ArchivedItem::Subtask { id, .. } => engine.unarchive_subtask(*id),
                };
                match result {
                    Ok(()) => {
                        state.status_message = Some("✓ Item unarchived".to_string());
                        refresh_archive_list(state, engine)?;
                        refresh_projects_list(state, engine)?;
                        update_stats(state, engine)?;
                    }
                    Err(e) => {
                        state.status_message = Some(format!("✗ {}", e));
                    }
                }
                if state.archive_items.is_empty() {
                    state.mode = AppMode::Browsing;
                }
            }
        }
        KeyCode::Char('d') => {
            // Soft-delete (move to trash) the selected item — not permanent.
            if let Some(item) = state.archive_items.get(state.archive_selected) {
                let result = match item {
                    engine::ArchivedItem::Project { id, .. } => engine.delete_project_by_id(*id),
                    engine::ArchivedItem::Task { id, .. } => engine.delete_task_by_id(*id),
                    engine::ArchivedItem::Subtask { id, .. } => engine.delete_subtask_by_id(*id),
                };
                match result {
                    Ok(true) => {
                        state.status_message = Some("✓ Moved to trash".to_string());
                    }
                    Ok(false) => {
                        state.status_message = Some("✗ Item not found".to_string());
                    }
                    Err(e) => {
                        state.status_message = Some(format!("✗ {}", e));
                    }
                }
                refresh_archive_list(state, engine)?;
                if state.archive_items.is_empty() {
                    state.mode = AppMode::Browsing;
                }
            }
        }
        KeyCode::Esc | KeyCode::Char('q') => {
            state.mode = AppMode::Browsing;
            state.archive_items.clear();
            state.archive_selected = 0;
        }
        _ => {}
    }

    Ok(())
}

/// Handle the archive confirmation prompt shown after pressing `a` in browsing.
pub(super) fn handle_archive_prompt(
    state: &mut AppState,
    key: crossterm::event::KeyEvent,
    engine: &Engine,
) -> anyhow::Result<()> {
    use crossterm::event::KeyCode;

    let target = if let AppMode::ArchivePrompt { target, .. } = &state.mode {
        target.clone()
    } else {
        return Ok(());
    };

    match key.code {
        KeyCode::Char('y') => {
            let result = match &target {
                ArchiveTarget::Project(id) => engine.archive_project(*id),
                ArchiveTarget::Task(id) => engine.archive_task(*id),
                ArchiveTarget::Subtask(id) => engine.archive_subtask(*id),
            };
            match result {
                Ok(()) => {
                    state.status_message = Some("✓ Archived".to_string());
                }
                Err(e) => {
                    state.status_message = Some(format!("✗ {}", e));
                }
            }
            refresh_projects_list(state, engine)?;
            update_stats(state, engine)?;
            state.mode = AppMode::Browsing;
        }
        KeyCode::Char('n') | KeyCode::Esc => {
            state.mode = AppMode::Browsing;
        }
        _ => {}
    }

    Ok(())
}

/// Refresh the archive list from the engine and clamp the selection.
fn refresh_archive_list(state: &mut AppState, engine: &Engine) -> anyhow::Result<()> {
    state.archive_items = engine.list_archived_items()?;
    if state.archive_selected >= state.archive_items.len() {
        state.archive_selected = state.archive_items.len().saturating_sub(1);
    }
    Ok(())
}

/// Reload the projects sidebar from the engine and clamp the selection.
fn refresh_projects_list(state: &mut AppState, engine: &Engine) -> anyhow::Result<()> {
    state.projects = engine.list_projects()?;
    state.filtered_projects = (0..state.projects.len()).collect();
    if state.selected >= state.projects.len() {
        state.selected = state.projects.len().saturating_sub(1);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{AppContext, handle_key};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn make_key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn enter_archive(state: &mut AppState, engine: &Engine) {
        handle_key(state, make_key(KeyCode::Char(':')), engine).unwrap();
        for c in "archive".chars() {
            handle_key(state, make_key(KeyCode::Char(c)), engine).unwrap();
        }
        handle_key(state, make_key(KeyCode::Enter), engine).unwrap();
    }

    fn setup_done_project(engine: &Engine) -> (i64, i64) {
        let p = engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine.toggle_done_by_id(t.id).unwrap();
        (p.id, t.id)
    }

    #[test]
    fn test_archive_done_task_from_browsing() {
        let engine = Engine::open(":memory:").unwrap();
        let (_, t_id) = setup_done_project(&engine);
        let mut state = AppState::new(&engine).unwrap();

        handle_key(&mut state, make_key(KeyCode::Enter), &engine).unwrap();
        assert!(matches!(state.context, AppContext::Project { .. }));

        handle_key(&mut state, make_key(KeyCode::Char('a')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::ArchivePrompt { .. }));

        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(engine.list_tasks("proj").unwrap().is_empty());
        assert!(
            engine
                .list_archived_items()
                .unwrap()
                .iter()
                .any(|i| matches!(i, engine::ArchivedItem::Task { id, .. } if *id == t_id))
        );
    }

    #[test]
    fn test_archive_pending_task_shows_error() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "d").unwrap();
        engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        let mut state = AppState::new(&engine).unwrap();

        handle_key(&mut state, make_key(KeyCode::Enter), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('a')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(state.status_message.as_ref().unwrap().contains("not done"));
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);
    }

    #[test]
    fn test_archive_done_project_from_home() {
        let engine = Engine::open(":memory:").unwrap();
        let (p_id, _) = setup_done_project(&engine);
        let mut state = AppState::new(&engine).unwrap();

        handle_key(&mut state, make_key(KeyCode::Char('a')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::ArchivePrompt { .. }));

        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(engine.list_projects().unwrap().is_empty());
        assert!(
            engine
                .get_project_by_id(p_id)
                .unwrap()
                .archived_at
                .is_some()
        );
    }

    #[test]
    fn test_archive_project_with_pending_task_shows_error() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "d").unwrap();
        engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        let mut state = AppState::new(&engine).unwrap();

        handle_key(&mut state, make_key(KeyCode::Char('a')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(state.status_message.as_ref().unwrap().contains("not done"));
    }

    #[test]
    fn test_archive_command_enters_archive_mode() {
        let engine = Engine::open(":memory:").unwrap();
        setup_done_project(&engine);
        let mut state = AppState::new(&engine).unwrap();

        handle_key(&mut state, make_key(KeyCode::Char('a')), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();

        enter_archive(&mut state, &engine);
        assert!(matches!(state.mode, AppMode::Archive));
        // The archived project plus its cascaded task.
        assert_eq!(state.archive_items.len(), 2);
    }

    #[test]
    fn test_archive_command_with_no_items() {
        let engine = Engine::open(":memory:").unwrap();
        let mut state = AppState::new(&engine).unwrap();
        enter_archive(&mut state, &engine);
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(state.status_message.is_some());
    }

    #[test]
    fn test_archive_view_unarchive_on_enter() {
        let engine = Engine::open(":memory:").unwrap();
        setup_done_project(&engine);
        let mut state = AppState::new(&engine).unwrap();

        handle_key(&mut state, make_key(KeyCode::Char('a')), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();
        enter_archive(&mut state, &engine);
        assert_eq!(state.archive_items.len(), 2);

        handle_key(&mut state, make_key(KeyCode::Enter), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);
    }

    #[test]
    fn test_archive_view_d_moves_to_trash() {
        let engine = Engine::open(":memory:").unwrap();
        let (p_id, _) = setup_done_project(&engine);
        let mut state = AppState::new(&engine).unwrap();

        handle_key(&mut state, make_key(KeyCode::Char('a')), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();
        enter_archive(&mut state, &engine);
        assert_eq!(state.archive_items.len(), 2);

        handle_key(&mut state, make_key(KeyCode::Char('d')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(engine.get_project_by_id(p_id).unwrap().deleted_at.is_some());
        assert_eq!(engine.list_deleted_items().unwrap().len(), 1);
    }

    #[test]
    fn test_archive_view_navigation_and_exit() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("p1", "d").unwrap();
        engine.create_project("p2", "d").unwrap();
        for p in ["p1", "p2"] {
            let t = engine.create_task(p, "t1", "d", 1, None, None).unwrap();
            engine.toggle_done_by_id(t.id).unwrap();
        }
        let mut state = AppState::new(&engine).unwrap();

        handle_key(&mut state, make_key(KeyCode::Char('a')), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('j')), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('a')), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();

        enter_archive(&mut state, &engine);
        assert!(matches!(state.mode, AppMode::Archive));
        // Two projects plus their cascaded tasks.
        assert_eq!(state.archive_items.len(), 4);

        handle_key(&mut state, make_key(KeyCode::Char('j')), &engine).unwrap();
        assert_eq!(state.archive_selected, 1);
        handle_key(&mut state, make_key(KeyCode::Char('k')), &engine).unwrap();
        assert_eq!(state.archive_selected, 0);

        handle_key(&mut state, make_key(KeyCode::Esc), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(state.archive_items.is_empty());
    }
}
