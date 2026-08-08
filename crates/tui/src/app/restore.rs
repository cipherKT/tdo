use crate::app::{AppMode, AppState};
use engine::Engine;

/// Handle keyboard input while in restore mode (`:restore` view).
pub(super) fn handle_restore(
    state: &mut AppState,
    key: crossterm::event::KeyEvent,
    engine: &Engine,
) -> anyhow::Result<()> {
    use crossterm::event::KeyCode;

    match key.code {
        KeyCode::Char('j') | KeyCode::Down => {
            if !state.restore_items.is_empty() {
                state.restore_selected = (state.restore_selected + 1) % state.restore_items.len();
            }
        }
        KeyCode::Char('k') | KeyCode::Up => {
            if !state.restore_items.is_empty() {
                state.restore_selected = state.restore_selected.saturating_sub(1);
            }
        }
        KeyCode::Enter => {
            // Restore the selected item.
            if let Some(item) = state.restore_items.get(state.restore_selected) {
                match item {
                    engine::DeletedItem::Project { id, .. } => match engine.restore_project(*id) {
                        Ok(()) => {
                            state.status_message = Some("✓ Project restored".to_string());
                            refresh_restore_list(state, engine)?;
                            // Reload the project list so the restored project shows
                            // up in the sidebar without restarting the app.
                            refresh_projects_list(state, engine)?;
                        }
                        Err(e) => {
                            state.status_message = Some(format!("✗ {}", e));
                        }
                    },
                    engine::DeletedItem::Task { id, .. } => match engine.restore_task(*id) {
                        Ok(()) => {
                            state.status_message = Some("✓ Task restored".to_string());
                            refresh_restore_list(state, engine)?;
                        }
                        Err(e) => {
                            state.status_message = Some(format!("✗ {}", e));
                        }
                    },
                }
                // If the list is now empty, go back to browsing.
                if state.restore_items.is_empty() {
                    state.mode = AppMode::Browsing;
                }
            }
        }
        KeyCode::Char('d') => {
            // Purge (permanently delete) the selected item — ask for confirmation.
            if let Some(item) = state.restore_items.get(state.restore_selected) {
                let (message, target_name) = match item {
                    engine::DeletedItem::Project { name, .. } => (
                        format!(
                            "permanently delete project '{}'? This cannot be undone. (y/n)",
                            name
                        ),
                        name.clone(),
                    ),
                    engine::DeletedItem::Task {
                        name, project_name, ..
                    } => (
                        format!(
                            "permanently delete task '{}' from '{}'? This cannot be undone. (y/n)",
                            name, project_name
                        ),
                        name.clone(),
                    ),
                };
                // Clear any lingering status message (e.g. the success toast
                // from the previous purge) so the confirmation is visible in
                // the hint bar instead of being hidden behind it.
                state.status_message = None;
                state.mode = AppMode::RestorePurgeConfirm {
                    message,
                    target_name,
                };
            }
        }
        KeyCode::Esc | KeyCode::Char('q') => {
            state.mode = AppMode::Browsing;
            state.restore_items.clear();
            state.restore_selected = 0;
        }
        _ => {}
    }

    Ok(())
}

/// Handle keyboard input while in restore-purge-confirm mode.
pub(super) fn handle_restore_purge_confirm(
    state: &mut AppState,
    key: crossterm::event::KeyEvent,
    engine: &Engine,
) -> anyhow::Result<()> {
    use crossterm::event::KeyCode;

    match key.code {
        KeyCode::Char('y') => {
            if let Some(item) = state.restore_items.get(state.restore_selected) {
                match item {
                    engine::DeletedItem::Project { id, .. } => match engine.purge_project(*id) {
                        Ok(true) => {
                            state.status_message =
                                Some("✓ Project permanently deleted".to_string());
                        }
                        Ok(false) => {
                            state.status_message = Some("✗ Project not found".to_string());
                        }
                        Err(e) => {
                            state.status_message = Some(format!("✗ {}", e));
                        }
                    },
                    engine::DeletedItem::Task { id, .. } => match engine.purge_task(*id) {
                        Ok(true) => {
                            state.status_message = Some("✓ Task permanently deleted".to_string());
                        }
                        Ok(false) => {
                            state.status_message = Some("✗ Task not found".to_string());
                        }
                        Err(e) => {
                            state.status_message = Some(format!("✗ {}", e));
                        }
                    },
                }
                refresh_restore_list(state, engine)?;
                if state.restore_items.is_empty() {
                    state.mode = AppMode::Browsing;
                } else {
                    state.mode = AppMode::Restore;
                }
            } else {
                state.mode = AppMode::Restore;
            }
        }
        KeyCode::Char('n') | KeyCode::Esc => {
            state.mode = AppMode::Restore;
        }
        _ => {}
    }

    Ok(())
}

/// Refresh the restore list from the engine and clamp the selection.
fn refresh_restore_list(state: &mut AppState, engine: &Engine) -> anyhow::Result<()> {
    state.restore_items = engine.list_deleted_items()?;
    if state.restore_selected >= state.restore_items.len() {
        state.restore_selected = state.restore_items.len().saturating_sub(1);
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
    use crate::app::handle_key;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn make_key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn enter_restore(state: &mut AppState, engine: &Engine) {
        handle_key(state, make_key(KeyCode::Char(':')), engine).unwrap();
        for c in "restore".chars() {
            handle_key(state, make_key(KeyCode::Char(c)), engine).unwrap();
        }
        handle_key(state, make_key(KeyCode::Enter), engine).unwrap();
    }

    #[test]
    fn test_restore_command_enters_restore_mode() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "d").unwrap();
        engine.delete_project("proj").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert!(matches!(state.mode, AppMode::Restore));
        assert_eq!(state.restore_items.len(), 1);
    }

    #[test]
    fn test_restore_command_with_no_deleted_items() {
        let engine = Engine::open(":memory:").unwrap();
        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(state.status_message.is_some());
    }

    #[test]
    fn test_restore_selection_navigation_and_exit() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("p1", "d").unwrap();
        engine.create_project("p2", "d").unwrap();
        engine.delete_project("p1").unwrap();
        engine.delete_project("p2").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert!(matches!(state.mode, AppMode::Restore));
        assert_eq!(state.restore_items.len(), 2);

        handle_key(&mut state, make_key(KeyCode::Char('j')), &engine).unwrap();
        assert_eq!(state.restore_selected, 1);
        handle_key(&mut state, make_key(KeyCode::Char('k')), &engine).unwrap();
        assert_eq!(state.restore_selected, 0);

        handle_key(&mut state, make_key(KeyCode::Esc), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(state.restore_items.is_empty());
    }

    #[test]
    fn test_restore_restores_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "d").unwrap();
        engine.delete_project("proj").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert_eq!(state.restore_items.len(), 1);

        handle_key(&mut state, make_key(KeyCode::Enter), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert_eq!(engine.list_projects().unwrap().len(), 1);
    }

    #[test]
    fn test_restore_restores_project_refreshes_sidebar() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "d").unwrap();
        engine.delete_project("proj").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        assert!(state.projects.is_empty());

        enter_restore(&mut state, &engine);
        handle_key(&mut state, make_key(KeyCode::Enter), &engine).unwrap();

        assert_eq!(state.projects.len(), 1);
        assert_eq!(state.projects[0].name, "proj");
        assert_eq!(state.filtered_projects.len(), 1);
    }

    #[test]
    fn test_restore_restores_task() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine.delete_task_by_id(t.id).unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert_eq!(state.restore_items.len(), 1);

        handle_key(&mut state, make_key(KeyCode::Enter), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);
    }

    #[test]
    fn test_restore_name_conflict_shows_message() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "d").unwrap();
        engine.delete_project("proj").unwrap();
        engine.create_project("proj", "new").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert_eq!(state.restore_items.len(), 1);

        handle_key(&mut state, make_key(KeyCode::Enter), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Restore));
        assert!(
            state
                .status_message
                .as_ref()
                .unwrap()
                .contains("already exists")
        );
        // Conflict restore must not wipe the item from the list.
        assert_eq!(state.restore_items.len(), 1);
    }

    #[test]
    fn test_restore_purge_flow() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "d").unwrap();
        engine.delete_project("proj").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert_eq!(state.restore_items.len(), 1);

        handle_key(&mut state, make_key(KeyCode::Char('d')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::RestorePurgeConfirm { .. }));

        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Browsing));
        assert!(state.restore_items.is_empty());
        assert_eq!(engine.list_deleted_items().unwrap().len(), 0);
    }

    #[test]
    fn test_restore_purge_cancel_keeps_item() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "d").unwrap();
        engine.delete_project("proj").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert_eq!(state.restore_items.len(), 1);

        handle_key(&mut state, make_key(KeyCode::Char('d')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::RestorePurgeConfirm { .. }));

        handle_key(&mut state, make_key(KeyCode::Char('n')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Restore));
        assert_eq!(state.restore_items.len(), 1);
        assert_eq!(engine.list_deleted_items().unwrap().len(), 1);
    }

    #[test]
    fn test_restore_purge_keeps_remaining_items_in_restore_mode() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("p1", "d").unwrap();
        engine.create_project("p2", "d").unwrap();
        engine.delete_project("p1").unwrap();
        engine.delete_project("p2").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert_eq!(state.restore_items.len(), 2);

        handle_key(&mut state, make_key(KeyCode::Char('d')), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Restore));
        assert_eq!(state.restore_items.len(), 1);
    }

    #[test]
    fn test_restore_purge_confirm_not_hidden_by_previous_status() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("p1", "d").unwrap();
        engine.create_project("p2", "d").unwrap();
        engine.delete_project("p1").unwrap();
        engine.delete_project("p2").unwrap();

        let mut state = AppState::new(&engine).unwrap();
        enter_restore(&mut state, &engine);
        assert_eq!(state.restore_items.len(), 2);

        // Purge the first item.
        handle_key(&mut state, make_key(KeyCode::Char('d')), &engine).unwrap();
        handle_key(&mut state, make_key(KeyCode::Char('y')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::Restore));
        // Success toast is set from the purge.
        assert!(state.status_message.is_some());

        // Pressing 'd' on the next item must surface the confirmation prompt
        // in the hint bar, not the stale success toast.
        handle_key(&mut state, make_key(KeyCode::Char('d')), &engine).unwrap();
        assert!(matches!(state.mode, AppMode::RestorePurgeConfirm { .. }));
        assert!(state.status_message.is_none());
    }
}
