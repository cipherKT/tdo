use crate::{Engine, StoreError};
use rusqlite::Result;

impl Engine {
    /// Archive a project. All tasks must be done.
    pub fn archive_project(&self, id: i64) -> Result<(), StoreError> {
        // Check project exists
        let project = self.get_project_by_id(id)?;

        // Check all tasks are done
        let pending: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM tasks WHERE project_id = ?1 AND done = FALSE AND deleted_at IS NULL AND archived_at IS NULL",
            [id],
            |row| row.get(0),
        )?;
        if pending > 0 {
            return Err(StoreError::NotDone(format!(
                "cannot archive project '{}': {} tasks are not done",
                project.name, pending
            )));
        }

        let now = chrono::Utc::now();
        self.conn.execute(
            "UPDATE projects SET archived_at = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        )?;
        // Cascade to tasks
        self.conn.execute(
            "UPDATE tasks SET archived_at = ?1 WHERE project_id = ?2 AND deleted_at IS NULL AND archived_at IS NULL",
            rusqlite::params![now, id],
        )?;
        // Cascade to subtasks
        self.conn.execute(
            "UPDATE subtasks SET archived_at = ?1 WHERE task_id IN (SELECT id FROM tasks WHERE project_id = ?2) AND archived_at IS NULL",
            rusqlite::params![now, id],
        )?;
        Ok(())
    }

    /// Archive a task. Task must be done.
    pub fn archive_task(&self, id: i64) -> Result<(), StoreError> {
        let task = self.get_task_by_id(id)?;
        if !task.done {
            return Err(StoreError::NotDone(format!(
                "cannot archive task '{}': it is not done",
                task.name
            )));
        }
        let now = chrono::Utc::now();
        self.conn.execute(
            "UPDATE tasks SET archived_at = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        )?;
        // Cascade to subtasks
        self.conn.execute(
            "UPDATE subtasks SET archived_at = ?1 WHERE task_id = ?2 AND archived_at IS NULL",
            rusqlite::params![now, id],
        )?;
        Ok(())
    }

    /// Archive a subtask. Subtask must be done.
    pub fn archive_subtask(&self, id: i64) -> Result<(), StoreError> {
        let subtask = self.get_subtask_by_id(id)?;
        if !subtask.done {
            return Err(StoreError::NotDone(format!(
                "cannot archive subtask '{}': it is not done",
                subtask.name
            )));
        }
        let now = chrono::Utc::now();
        self.conn.execute(
            "UPDATE subtasks SET archived_at = ?1 WHERE id = ?2",
            rusqlite::params![now, id],
        )?;
        Ok(())
    }

    /// Unarchive a project and all its tasks/subtasks.
    pub fn unarchive_project(&self, id: i64) -> Result<(), StoreError> {
        self.conn
            .execute("UPDATE projects SET archived_at = NULL WHERE id = ?1", [id])?;
        // Unarchive all tasks in project
        self.conn.execute(
            "UPDATE tasks SET archived_at = NULL WHERE project_id = ?1",
            [id],
        )?;
        // Unarchive all subtasks in project's tasks
        self.conn.execute(
            "UPDATE subtasks SET archived_at = NULL WHERE task_id IN (SELECT id FROM tasks WHERE project_id = ?1)",
            [id],
        )?;
        Ok(())
    }

    /// Unarchive a task and all its subtasks. If parent project is archived, also unarchive it.
    pub fn unarchive_task(&self, id: i64) -> Result<(), StoreError> {
        let task = self.get_task_by_id(id)?;

        // Unarchive task
        self.conn
            .execute("UPDATE tasks SET archived_at = NULL WHERE id = ?1", [id])?;
        // Unarchive subtasks
        self.conn.execute(
            "UPDATE subtasks SET archived_at = NULL WHERE task_id = ?1",
            [id],
        )?;
        // If parent project is archived, unarchive it too
        self.conn.execute(
            "UPDATE projects SET archived_at = NULL WHERE id = ?1 AND archived_at IS NOT NULL",
            [task.project_id],
        )?;
        Ok(())
    }

    /// Unarchive a subtask.
    pub fn unarchive_subtask(&self, id: i64) -> Result<(), StoreError> {
        self.conn
            .execute("UPDATE subtasks SET archived_at = NULL WHERE id = ?1", [id])?;
        Ok(())
    }

    /// List all archived items for the archive view.
    pub fn list_archived_items(&self) -> Result<Vec<crate::models::ArchivedItem>, StoreError> {
        let mut items = Vec::new();

        // Archived projects
        let mut stmt = self.conn.prepare(
            "SELECT id, name, archived_at FROM projects WHERE archived_at IS NOT NULL AND deleted_at IS NULL ORDER BY archived_at DESC"
        )?;
        let project_rows = stmt.query_map([], |row| {
            Ok(crate::models::ArchivedItem::Project {
                id: row.get(0)?,
                name: row.get(1)?,
                archived_at: row.get(2)?,
            })
        })?;
        items.extend(project_rows.collect::<std::result::Result<Vec<_>, _>>()?);

        // Archived tasks (with subtask count)
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.name, p.name, t.archived_at,
                    (SELECT COUNT(*) FROM subtasks WHERE task_id = t.id) as subtask_count
             FROM tasks t
             JOIN projects p ON t.project_id = p.id
             WHERE t.archived_at IS NOT NULL AND t.deleted_at IS NULL AND p.deleted_at IS NULL
             ORDER BY t.archived_at DESC",
        )?;
        let task_rows = stmt.query_map([], |row| {
            Ok(crate::models::ArchivedItem::Task {
                id: row.get(0)?,
                name: row.get(1)?,
                project_name: row.get(2)?,
                archived_at: row.get(3)?,
                subtask_count: row.get(4)?,
            })
        })?;
        items.extend(task_rows.collect::<std::result::Result<Vec<_>, _>>()?);

        // Archived subtasks whose parent task is NOT archived (independently archived)
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.name, t.name, p.name, s.archived_at
             FROM subtasks s
             JOIN tasks t ON s.task_id = t.id
             JOIN projects p ON t.project_id = p.id
             WHERE s.archived_at IS NOT NULL AND t.archived_at IS NULL AND t.deleted_at IS NULL AND p.deleted_at IS NULL
             ORDER BY s.archived_at DESC"
        )?;
        let subtask_rows = stmt.query_map([], |row| {
            Ok(crate::models::ArchivedItem::Subtask {
                id: row.get(0)?,
                name: row.get(1)?,
                parent_task_name: row.get(2)?,
                project_name: row.get(3)?,
                archived_at: row.get(4)?,
            })
        })?;
        items.extend(subtask_rows.collect::<std::result::Result<Vec<_>, _>>()?);

        // Sort all by archived_at descending
        items.sort_by(|a, b| {
            let da = match a {
                crate::models::ArchivedItem::Project { archived_at, .. } => archived_at,
                crate::models::ArchivedItem::Task { archived_at, .. } => archived_at,
                crate::models::ArchivedItem::Subtask { archived_at, .. } => archived_at,
            };
            let db = match b {
                crate::models::ArchivedItem::Project { archived_at, .. } => archived_at,
                crate::models::ArchivedItem::Task { archived_at, .. } => archived_at,
                crate::models::ArchivedItem::Subtask { archived_at, .. } => archived_at,
            };
            db.cmp(da)
        });

        Ok(items)
    }

    /// Auto-archive tasks and subtasks that have been done for 30+ days.
    /// For legacy items without done_at, uses created_at with 90-day threshold.
    pub fn auto_archive(&self) -> Result<(), StoreError> {
        let now = chrono::Utc::now();
        let done_cutoff = now - chrono::Duration::days(30);
        let legacy_cutoff = now - chrono::Duration::days(90);

        // Auto-archive tasks: done_at set and 30+ days ago
        self.conn.execute(
            "UPDATE tasks SET archived_at = ?1 WHERE done = TRUE AND archived_at IS NULL AND deleted_at IS NULL AND done_at IS NOT NULL AND done_at <= ?2",
            rusqlite::params![now, done_cutoff],
        )?;

        // Auto-archive tasks: legacy (done_at is NULL), use created_at with 90-day threshold
        self.conn.execute(
            "UPDATE tasks SET archived_at = ?1 WHERE done = TRUE AND archived_at IS NULL AND deleted_at IS NULL AND done_at IS NULL AND created_at <= ?2",
            rusqlite::params![now, legacy_cutoff],
        )?;

        // Cascade: archive subtasks of newly archived tasks
        self.conn.execute(
            "UPDATE subtasks SET archived_at = ?1 WHERE archived_at IS NULL AND task_id IN (SELECT id FROM tasks WHERE archived_at IS NOT NULL)",
            rusqlite::params![now],
        )?;

        // Auto-archive subtasks independently: done_at set and 30+ days ago
        self.conn.execute(
            "UPDATE subtasks SET archived_at = ?1 WHERE done = TRUE AND archived_at IS NULL AND done_at IS NOT NULL AND done_at <= ?2",
            rusqlite::params![now, done_cutoff],
        )?;

        // Auto-archive subtasks: legacy (done_at is NULL), use created_at with 90-day threshold
        self.conn.execute(
            "UPDATE subtasks SET archived_at = ?1 WHERE done = TRUE AND archived_at IS NULL AND done_at IS NULL AND created_at <= ?2",
            rusqlite::params![now, legacy_cutoff],
        )?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ArchivedItem, Engine};

    fn open() -> Engine {
        Engine::open(":memory:").unwrap()
    }

    #[test]
    fn test_done_at_tracks_toggle() {
        let engine = open();
        engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();

        assert!(engine.get_task_by_id(t.id).unwrap().done_at.is_none());

        engine.toggle_done_by_id(t.id).unwrap();
        assert!(engine.get_task_by_id(t.id).unwrap().done_at.is_some());

        engine.toggle_done_by_id(t.id).unwrap();
        assert!(engine.get_task_by_id(t.id).unwrap().done_at.is_none());
    }

    #[test]
    fn test_subtask_done_at_tracks_toggle() {
        let engine = open();
        engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        let s = engine.create_subtask("proj", "t1", "s1", None).unwrap();

        assert!(engine.get_subtask_by_id(s.id).unwrap().done_at.is_none());

        engine.toggle_subtask_done_by_id(s.id).unwrap();
        assert!(engine.get_subtask_by_id(s.id).unwrap().done_at.is_some());

        engine.toggle_subtask_done_by_id(s.id).unwrap();
        assert!(engine.get_subtask_by_id(s.id).unwrap().done_at.is_none());
        assert_eq!(t.id, s.task_id);
    }

    #[test]
    fn test_archive_subtask_requires_done() {
        let engine = open();
        engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        let s = engine.create_subtask("proj", "t1", "s1", None).unwrap();

        let err = engine.archive_subtask(s.id).unwrap_err();
        assert!(matches!(err, StoreError::NotDone(_)));
        assert!(
            engine
                .get_subtask_by_id(s.id)
                .unwrap()
                .archived_at
                .is_none()
        );

        engine.toggle_subtask_done_by_id(s.id).unwrap();
        engine.archive_subtask(s.id).unwrap();
        assert!(
            engine
                .get_subtask_by_id(s.id)
                .unwrap()
                .archived_at
                .is_some()
        );
        // Subtask is hidden from listing.
        assert!(engine.get_subtasks_for_task(t.id).unwrap().is_empty());
    }

    #[test]
    fn test_archive_task_requires_done_and_cascades() {
        let engine = open();
        engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        let s = engine.create_subtask("proj", "t1", "s1", None).unwrap();

        let err = engine.archive_task(t.id).unwrap_err();
        assert!(matches!(err, StoreError::NotDone(_)));

        engine.toggle_subtask_done_by_id(s.id).unwrap();
        engine.toggle_done_by_id(t.id).unwrap();
        engine.archive_task(t.id).unwrap();

        assert!(engine.get_task_by_id(t.id).unwrap().archived_at.is_some());
        assert!(
            engine
                .get_subtask_by_id(s.id)
                .unwrap()
                .archived_at
                .is_some()
        );
        assert!(engine.list_tasks("proj").unwrap().is_empty());
    }

    #[test]
    fn test_archive_project_requires_all_tasks_done() {
        let engine = open();
        let p = engine.create_project("proj", "d").unwrap();
        let t1 = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        let t2 = engine
            .create_task("proj", "t2", "d", 1, None, None)
            .unwrap();

        let err = engine.archive_project(p.id).unwrap_err();
        assert!(matches!(err, StoreError::NotDone(_)));

        // One pending task is still enough to block archiving.
        engine.toggle_done_by_id(t1.id).unwrap();
        let err = engine.archive_project(p.id).unwrap_err();
        assert!(matches!(err, StoreError::NotDone(_)));

        engine.toggle_done_by_id(t2.id).unwrap();
        engine.archive_project(p.id).unwrap();

        assert!(
            engine
                .get_project_by_id(p.id)
                .unwrap()
                .archived_at
                .is_some()
        );
        assert!(engine.list_projects().unwrap().is_empty());
    }

    #[test]
    fn test_archive_project_cascades_to_tasks_and_subtasks() {
        let engine = open();
        let p = engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        let s = engine.create_subtask("proj", "t1", "s1", None).unwrap();
        engine.toggle_subtask_done_by_id(s.id).unwrap();
        engine.toggle_done_by_id(t.id).unwrap();

        engine.archive_project(p.id).unwrap();

        assert!(engine.get_task_by_id(t.id).unwrap().archived_at.is_some());
        assert!(
            engine
                .get_subtask_by_id(s.id)
                .unwrap()
                .archived_at
                .is_some()
        );
    }

    #[test]
    fn test_unarchive_restores_items_to_view() {
        let engine = open();
        engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine.toggle_done_by_id(t.id).unwrap();
        engine.archive_task(t.id).unwrap();

        assert!(engine.list_tasks("proj").unwrap().is_empty());
        engine.unarchive_task(t.id).unwrap();
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);
        // Item stays done after unarchive.
        assert!(engine.get_task_by_id(t.id).unwrap().done);
    }

    #[test]
    fn test_unarchive_task_unarchives_parent_project() {
        let engine = open();
        let p = engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine.toggle_done_by_id(t.id).unwrap();
        engine.archive_project(p.id).unwrap();

        assert!(engine.list_projects().unwrap().is_empty());

        engine.unarchive_task(t.id).unwrap();
        assert_eq!(engine.list_projects().unwrap().len(), 1);
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);
    }

    #[test]
    fn test_list_archived_items_kinds() {
        let engine = open();
        let p = engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        let s = engine.create_subtask("proj", "t1", "s1", None).unwrap();
        engine.toggle_subtask_done_by_id(s.id).unwrap();
        engine.toggle_done_by_id(t.id).unwrap();

        // A standalone archived subtask under a still-active task.
        let t2 = engine
            .create_task("proj", "t2", "d", 1, None, None)
            .unwrap();
        let s2 = engine.create_subtask("proj", "t2", "s2", None).unwrap();
        engine.toggle_subtask_done_by_id(s2.id).unwrap();
        engine.archive_subtask(s2.id).unwrap();
        // s2 is hidden from the parent task's active subtask list.
        assert!(engine.get_subtasks_for_task(t2.id).unwrap().is_empty());

        // Before archiving the project, s2 is listed as an independent subtask.
        let items = engine.list_archived_items().unwrap();
        assert!(
            items
                .iter()
                .any(|i| matches!(i, ArchivedItem::Subtask { name, .. } if name == "s2"))
        );

        engine.toggle_done_by_id(t2.id).unwrap();

        // Archive the whole project.
        engine.archive_project(p.id).unwrap();

        let items = engine.list_archived_items().unwrap();
        assert!(
            items
                .iter()
                .any(|i| matches!(i, ArchivedItem::Project { name, .. } if name == "proj"))
        );
        assert!(
            items
                .iter()
                .any(|i| matches!(i, ArchivedItem::Task { name, .. } if name == "t1"))
        );
        // s2 is no longer listed once its parent task is archived.
        assert!(
            !items
                .iter()
                .any(|i| matches!(i, ArchivedItem::Subtask { name, .. } if name == "s2"))
        );
    }

    #[test]
    fn test_auto_archive_done_at_threshold() {
        let engine = open();
        engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine.toggle_done_by_id(t.id).unwrap();

        // Recent completion stays visible.
        engine.auto_archive().unwrap();
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);

        // Backdate done_at beyond 30 days.
        engine
            .conn
            .execute(
                "UPDATE tasks SET done_at = ?1 WHERE id = ?2",
                (chrono::Utc::now() - chrono::Duration::days(40), t.id),
            )
            .unwrap();
        engine.auto_archive().unwrap();
        assert!(engine.list_tasks("proj").unwrap().is_empty());
        assert!(engine.get_task_by_id(t.id).unwrap().archived_at.is_some());
    }

    #[test]
    fn test_auto_archive_legacy_created_at_threshold() {
        let engine = open();
        engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        // Simulate a legacy item: done, no done_at, created long ago.
        engine
            .conn
            .execute(
                "UPDATE tasks SET done = TRUE, done_at = NULL, created_at = ?1 WHERE id = ?2",
                (chrono::Utc::now() - chrono::Duration::days(100), t.id),
            )
            .unwrap();
        engine.auto_archive().unwrap();
        assert!(engine.list_tasks("proj").unwrap().is_empty());
    }

    #[test]
    fn test_archived_name_can_be_reused() {
        let engine = open();
        engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine.toggle_done_by_id(t.id).unwrap();
        engine.archive_task(t.id).unwrap();

        // Archived task no longer blocks a new pending task with the same name.
        let t2 = engine
            .create_task("proj", "t1", "d", 2, None, None)
            .unwrap();
        assert_eq!(t2.name, "t1");
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);

        // Archived project name can be reused too.
        let p = engine.create_project("old", "d").unwrap();
        let old_t = engine.create_task("old", "x", "d", 1, None, None).unwrap();
        engine.toggle_done_by_id(old_t.id).unwrap();
        engine.archive_project(p.id).unwrap();
        engine.create_project("old", "new desc").unwrap();
        assert_eq!(engine.list_projects().unwrap().len(), 2);
    }

    #[test]
    fn test_soft_delete_archived_item_hides_it_from_archive_view() {
        let engine = open();
        let p = engine.create_project("proj", "d").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine.toggle_done_by_id(t.id).unwrap();
        engine.archive_project(p.id).unwrap();

        assert_eq!(engine.list_archived_items().unwrap().len(), 2);

        // Soft-delete the archived project -> its tasks no longer appear.
        engine.delete_project_by_id(p.id).unwrap();
        assert!(engine.list_archived_items().unwrap().is_empty());
    }
}
