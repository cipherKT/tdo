mod archive;
mod error;
mod models;
mod projects;
mod stats;
mod subtasks;
mod tags;
mod tasks;

use rusqlite::Connection;
use std::path::Path;

pub use error::StoreError;
pub use models::{
    ArchivedItem, DeletedItem, NextTask, Project, ProjectPatch, Recurrence, Stats, Subtask,
    SubtaskPatch, Tag, Task, TaskPatch,
};

pub struct Engine {
    conn: Connection,
}

impl Engine {
    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Engine> {
        let conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        let engine = Engine { conn };
        engine.migrate()?;
        Ok(engine)
    }

    fn migrate(&self) -> rusqlite::Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS projects (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
                archived_at TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS tags (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL UNIQUE
            );
            CREATE TABLE IF NOT EXISTS project_tags (
                project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
                PRIMARY KEY (project_id, tag_id)
            );
            CREATE TABLE IF NOT EXISTS tasks (
                id INTEGER PRIMARY KEY,
                project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                priority INTEGER NOT NULL,
                due_date TIMESTAMP,
                recurrence TEXT,
                done BOOLEAN NOT NULL DEFAULT FALSE,
                created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
                done_at TIMESTAMP,
                archived_at TIMESTAMP
            );
            CREATE TABLE IF NOT EXISTS task_tags (
                task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
                tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
                PRIMARY KEY (task_id, tag_id)
            );
            CREATE TABLE IF NOT EXISTS subtasks (
                id INTEGER PRIMARY KEY,
                task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
                name TEXT NOT NULL,
                due_date TIMESTAMP,
                done BOOLEAN NOT NULL DEFAULT FALSE,
                created_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
                done_at TIMESTAMP,
                archived_at TIMESTAMP
            );
            CREATE INDEX IF NOT EXISTS idx_tasks_due ON tasks(due_date) WHERE done=FALSE;
            CREATE UNIQUE INDEX IF NOT EXISTS idx_tasks_name_per_project ON tasks(name, project_id) WHERE done = FALSE;
            CREATE UNIQUE INDEX IF NOT EXISTS idx_subtasks_name_per_task ON subtasks(name, task_id);
            ",
        )?;
        let _ = self
            .conn
            .execute("ALTER TABLE subtasks ADD COLUMN due_date TIMESTAMP", []);
        let _ = self
            .conn
            .execute("ALTER TABLE tasks ADD COLUMN recurrence TEXT", []);
        let _ = self
            .conn
            .execute("ALTER TABLE projects ADD COLUMN deleted_at TIMESTAMP", []);
        let _ = self
            .conn
            .execute("ALTER TABLE tasks ADD COLUMN deleted_at TIMESTAMP", []);
        let _ = self
            .conn
            .execute("ALTER TABLE projects ADD COLUMN archived_at TIMESTAMP", []);
        let _ = self
            .conn
            .execute("ALTER TABLE tasks ADD COLUMN done_at TIMESTAMP", []);
        let _ = self
            .conn
            .execute("ALTER TABLE tasks ADD COLUMN archived_at TIMESTAMP", []);
        let _ = self
            .conn
            .execute("ALTER TABLE subtasks ADD COLUMN done_at TIMESTAMP", []);
        let _ = self
            .conn
            .execute("ALTER TABLE subtasks ADD COLUMN archived_at TIMESTAMP", []);
        let _ = self
            .conn
            .execute("DROP INDEX IF EXISTS idx_projects_name", []);
        let _ = self
            .conn
            .execute("DROP INDEX IF EXISTS idx_tasks_name_per_project", []);
        let _ = self
            .conn
            .execute("DROP INDEX IF EXISTS idx_subtasks_name_per_task", []);
        self.conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_projects_name ON projects(name) WHERE deleted_at IS NULL AND archived_at IS NULL",
            [],
        )?;
        self.conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_tasks_name_per_project ON tasks(name, project_id) WHERE done = FALSE AND deleted_at IS NULL AND archived_at IS NULL",
            [],
        )?;
        self.conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_subtasks_name_per_task ON subtasks(name, task_id) WHERE archived_at IS NULL",
            [],
        )?;
        Ok(())
    }

    pub fn list_deleted_items(
        &self,
    ) -> rusqlite::Result<Vec<crate::models::DeletedItem>, StoreError> {
        let mut items = self.list_deleted_projects()?;
        items.extend(self.list_deleted_tasks()?);
        items.sort_by(|a, b| {
            let da = match a {
                crate::models::DeletedItem::Project { deleted_at, .. } => deleted_at,
                crate::models::DeletedItem::Task { deleted_at, .. } => deleted_at,
            };
            let db = match b {
                crate::models::DeletedItem::Project { deleted_at, .. } => deleted_at,
                crate::models::DeletedItem::Task { deleted_at, .. } => deleted_at,
            };
            db.cmp(da)
        });
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_project_crud() {
        let engine = Engine::open(":memory:").unwrap();

        // Create project
        let p = engine.create_project("test_proj", "desc").unwrap();
        assert_eq!(p.name, "test_proj");
        assert_eq!(p.description, "desc");

        // Duplicate name should fail
        let err = engine.create_project("test_proj", "other").unwrap_err();
        assert!(matches!(err, StoreError::NameTaken(_)));

        // List projects
        let list = engine.list_projects().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "test_proj");

        // Project names
        let names = engine.project_names().unwrap();
        assert_eq!(names, vec!["test_proj".to_string()]);

        // Modify project
        let patch = ProjectPatch {
            name: Some("test_proj_new".to_string()),
            description: Some("new desc".to_string()),
        };
        let updated = engine.modify_project("test_proj", patch).unwrap().unwrap();
        assert_eq!(updated.name, "test_proj_new");
        assert_eq!(updated.description, "new desc");

        // Delete project
        let deleted = engine.delete_project("test_proj_new").unwrap();
        assert!(deleted);
        assert_eq!(engine.list_projects().unwrap().len(), 0);
    }

    #[test]
    fn test_task_crud() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();

        // Create task
        let t = engine
            .create_task("proj", "task1", "task desc", 1, None, None)
            .unwrap();
        assert_eq!(t.name, "task1");
        assert_eq!(t.priority, 1);
        assert!(!t.done);

        // Duplicate task name in same project should fail
        let err = engine
            .create_task("proj", "task1", "other", 2, None, None)
            .unwrap_err();
        assert!(matches!(err, StoreError::TaskNameTaken(_)));

        // List tasks
        let list = engine.list_tasks("proj").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "task1");

        // Toggle done
        let toggled = engine.toggle_done("proj", "task1").unwrap();
        assert!(toggled.done);

        // Modify task
        let patch = TaskPatch {
            name: Some("task1_new".to_string()),
            description: Some("new desc".to_string()),
            priority: Some(2),
            due_date: None,
            recurrence: None,
            done: Some(false),
        };
        let modified = engine.modify_task("proj", "task1", patch).unwrap().unwrap();
        assert_eq!(modified.name, "task1_new");
        assert_eq!(modified.description, "new desc");
        assert_eq!(modified.priority, 2);
        assert!(!modified.done);

        // Delete task
        let deleted = engine.delete_task("proj", "task1_new").unwrap();
        assert!(deleted);
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 0);
    }

    #[test]
    fn test_tags() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        engine
            .create_task("proj", "task1", "desc", 3, None, None)
            .unwrap();

        // Add tags to project
        engine
            .add_tags_to_project("proj", &["tag1", "tag2"])
            .unwrap();
        let p_tags = engine.get_tags_for_project("proj").unwrap();
        assert_eq!(p_tags.len(), 2);
        let mut p_tag_names: Vec<String> = p_tags.into_iter().map(|t| t.name).collect();
        p_tag_names.sort();
        assert_eq!(p_tag_names, vec!["tag1".to_string(), "tag2".to_string()]);

        // Remove tag from project
        let removed = engine.remove_tag_from_project("proj", "tag1").unwrap();
        assert!(removed);
        let p_tags = engine.get_tags_for_project("proj").unwrap();
        assert_eq!(p_tags.len(), 1);
        assert_eq!(p_tags[0].name, "tag2");

        // Add tags to task
        engine
            .add_tags_to_task("proj", "task1", &["task_tag"])
            .unwrap();
    }

    #[test]
    fn test_stats() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine
            .create_task("proj", "t2", "d", 2, None, None)
            .unwrap();

        let stats = engine.project_stats("proj").unwrap();
        assert_eq!(stats.total, 2);
        assert_eq!(stats.p1, 1);
        assert_eq!(stats.p2, 1);
        assert_eq!(stats.done, 0);

        engine.toggle_done("proj", "t1").unwrap();
        let stats = engine.project_stats("proj").unwrap();
        assert_eq!(stats.done, 1);

        let g_stats = engine.global_stats().unwrap();
        assert_eq!(g_stats.total, 2);
        assert_eq!(g_stats.done, 1);
    }

    #[test]
    fn test_pending_today_tasks() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj1", "desc1").unwrap();
        engine.create_project("proj2", "desc2").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();
        engine
            .create_task("proj1", "task1", "d", 1, Some(today), None)
            .unwrap();
        engine
            .create_task("proj2", "task2", "d", 2, Some(today), None)
            .unwrap();

        let tomorrow = today + chrono::Days::new(1);
        engine
            .create_task("proj1", "task3", "d", 3, Some(tomorrow), None)
            .unwrap();

        let pending_today = engine.list_pending_today_tasks().unwrap();
        assert_eq!(pending_today.len(), 2);
        assert_eq!(pending_today[0].task.name, "task1");
        assert_eq!(pending_today[0].project_name, "proj1");
        assert_eq!(pending_today[1].task.name, "task2");
        assert_eq!(pending_today[1].project_name, "proj2");
    }

    #[test]
    fn test_list_today_tasks() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();

        // 1. Initially, no tasks -> list_today_tasks() is empty
        assert!(engine.list_today_tasks().unwrap().is_empty());

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();
        let yesterday = today - chrono::Days::new(1);
        let tomorrow = today + chrono::Days::new(1);

        // 2. Future task -> not returned
        engine
            .create_task("proj", "future", "d", 1, Some(tomorrow), None)
            .unwrap();
        assert!(engine.list_today_tasks().unwrap().is_empty());

        // 3. Overdue pending task -> returned
        engine
            .create_task("proj", "overdue", "d", 3, Some(yesterday), None)
            .unwrap();
        let list = engine.list_today_tasks().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].task.name, "overdue");

        // 4. Today task -> returned alongside overdue
        engine
            .create_task("proj", "today_p2", "d", 2, Some(today), None)
            .unwrap();
        let list = engine.list_today_tasks().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].task.name, "today_p2");
        assert_eq!(list[1].task.name, "overdue");

        // 5. Overdue task (priority 1) -> returned first
        engine
            .create_task("proj", "overdue_p1", "d", 1, Some(yesterday), None)
            .unwrap();
        let list = engine.list_today_tasks().unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].task.name, "overdue_p1");
        assert_eq!(list[1].task.name, "today_p2");
        assert_eq!(list[2].task.name, "overdue");

        // 6. Completing an OVERDUE task -> it disappears (overdue + done = gone)
        engine.toggle_done("proj", "overdue_p1").unwrap();
        let list = engine.list_today_tasks().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].task.name, "today_p2");
        assert_eq!(list[1].task.name, "overdue");

        // 7. Completing a TODAY task -> it stays (today + done = persistent)
        engine.toggle_done("proj", "today_p2").unwrap();
        let list = engine.list_today_tasks().unwrap();
        assert_eq!(list.len(), 2);
        let names: Vec<&str> = list.iter().map(|t| t.task.name.as_str()).collect();
        assert!(names.contains(&"today_p2")); // still present, just marked done
        assert!(names.contains(&"overdue"));
        let done = list.iter().find(|t| t.task.name == "today_p2").unwrap();
        assert!(done.task.done);
    }

    #[test]
    fn test_subtasks() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        engine
            .create_task("proj", "task1", "task desc", 1, None, None)
            .unwrap();

        // 1. Create subtask
        let st1 = engine
            .create_subtask("proj", "task1", "sub1", None)
            .unwrap();
        assert_eq!(st1.name, "sub1");
        assert!(!st1.done);

        // Duplicate subtask name should fail
        let err = engine
            .create_subtask("proj", "task1", "sub1", None)
            .unwrap_err();
        assert!(matches!(err, StoreError::SubtaskNameTaken(_)));

        // 2. List subtasks
        let list = engine.list_subtasks("proj", "task1").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "sub1");

        // 3. Strict completion check: cannot mark task1 done since sub1 is undone
        let err = engine.toggle_done("proj", "task1").unwrap_err();
        assert!(matches!(err, StoreError::PendingSubtasks(_)));

        // 4. Toggle subtask done
        let st1 = engine.toggle_subtask_done("proj", "task1", "sub1").unwrap();
        assert!(st1.done);

        // 5. Now we can mark task1 done
        let t1 = engine.toggle_done("proj", "task1").unwrap();
        assert!(t1.done);

        // 6. Creating a new subtask (starts undone) should reopen the task
        let st2 = engine
            .create_subtask("proj", "task1", "sub2", None)
            .unwrap();
        assert_eq!(st2.name, "sub2");
        assert!(!st2.done);

        let t1 = engine.get_task_by_name("proj", "task1").unwrap();
        assert!(!t1.done); // Auto-reopened!

        // Complete sub2
        engine.toggle_subtask_done("proj", "task1", "sub2").unwrap();
        // Mark task1 done again
        engine.toggle_done("proj", "task1").unwrap();

        // 7. Toggling subtask undone should reopen task1
        engine.toggle_subtask_done("proj", "task1", "sub1").unwrap(); // sub1 is now undone
        let t1 = engine.get_task_by_name("proj", "task1").unwrap();
        assert!(!t1.done); // Auto-reopened!

        // 8. Delete subtask
        let deleted = engine.delete_subtask("proj", "task1", "sub1").unwrap();
        assert!(deleted);
        let list = engine.list_subtasks("proj", "task1").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "sub2");
    }
    #[test]
    fn test_subtask_due_dates() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();
        let tomorrow = today + chrono::Days::new(1);
        let yesterday = today - chrono::Days::new(1);

        engine
            .create_task("proj", "task1", "desc", 1, Some(today), None)
            .unwrap();

        // 1. Create subtask with valid due date (yesterday < today)
        let st1 = engine
            .create_subtask("proj", "task1", "sub1", Some(yesterday))
            .unwrap();
        assert_eq!(st1.due_date, Some(yesterday));

        // 2. Create subtask with invalid due date (tomorrow > today)
        let err = engine
            .create_subtask("proj", "task1", "sub2", Some(tomorrow))
            .unwrap_err();
        assert!(matches!(err, StoreError::InvalidDueDate(_)));

        // 3. Modify subtask with invalid due date
        let err = engine
            .modify_subtask(
                "proj",
                "task1",
                "sub1",
                SubtaskPatch {
                    name: None,
                    done: None,
                    due_date: Some(Some(tomorrow)),
                },
            )
            .unwrap_err();
        assert!(matches!(err, StoreError::InvalidDueDate(_)));

        // 4. Verify subtasks appear in list_today_tasks
        // We expect task1 (due today) and sub1 (due yesterday, so overdue <= today)
        let list = engine.list_today_tasks().unwrap();
        let has_task = list.iter().any(|t| t.task.name == "task1");
        let has_subtask = list.iter().any(|t| t.task.name == "task1 ↪ sub1");
        assert!(has_task);
        assert!(has_subtask);

        // 5. Verify subtasks appear in list_tasks_due_on and count_tasks_due_on
        use chrono::Datelike;
        let yesterday_local = yesterday.with_timezone(&chrono::Local);
        let year = yesterday_local.year();
        let month = yesterday_local.month();
        let day = yesterday_local.day();
        let count = engine.count_tasks_due_on(year, month, day).unwrap();
        assert_eq!(count, 1);

        let due_list = engine.list_tasks_due_on(year, month, day).unwrap();
        assert_eq!(due_list.len(), 1);
        assert_eq!(due_list[0].task.name, "task1 ↪ sub1");
    }

    #[test]
    fn test_subtask_ordering_done_last_then_by_due_date() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();
        let tomorrow = today + chrono::Days::new(1);

        engine
            .create_task("proj", "task1", "desc", 1, Some(tomorrow), None)
            .unwrap();

        // Create in a deliberately shuffled order: far-due, near-due, done.
        engine
            .create_subtask("proj", "task1", "far_due", Some(tomorrow))
            .unwrap();
        engine
            .create_subtask("proj", "task1", "near_due", Some(today))
            .unwrap();
        let done_sub = engine
            .create_subtask("proj", "task1", "done_sub", None)
            .unwrap();
        engine.toggle_subtask_done_by_id(done_sub.id).unwrap();
        engine
            .create_subtask("proj", "task1", "no_due", None)
            .unwrap();

        let list =
            engine.get_subtasks_for_task(engine.get_task_by_name("proj", "task1").unwrap().id);
        let subtasks = list.unwrap();
        let names: Vec<String> = subtasks.iter().map(|s| s.name.clone()).collect();
        // Incomplete first, ordered by due date (near first, no-due last);
        // completed subtasks always at the very end.
        assert_eq!(
            names,
            vec![
                "near_due".to_string(),
                "far_due".to_string(),
                "no_due".to_string(),
                "done_sub".to_string()
            ]
        );

        let list = engine.list_subtasks("proj", "task1").unwrap();
        let names: Vec<String> = list.iter().map(|s| s.name.clone()).collect();
        assert_eq!(
            names,
            vec![
                "near_due".to_string(),
                "far_due".to_string(),
                "no_due".to_string(),
                "done_sub".to_string()
            ]
        );
    }

    #[test]
    fn test_task_recurrence() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();
        // Create a repetitive task (daily)
        let t = engine
            .create_task(
                "proj",
                "daily_task",
                "desc",
                1,
                Some(today),
                Some("daily".to_string()),
            )
            .unwrap();
        assert_eq!(t.recurrence, Some("daily".to_string()));
        assert_eq!(t.due_date, Some(today));

        // Add subtask
        engine
            .create_subtask("proj", "daily_task", "sub1", Some(today))
            .unwrap();

        // Add tag
        engine
            .add_tags_to_task("proj", "daily_task", &["tag1"])
            .unwrap();

        // Complete subtask first
        engine
            .toggle_subtask_done("proj", "daily_task", "sub1")
            .unwrap();

        // Complete the task
        let updated = engine.toggle_done("proj", "daily_task").unwrap();
        assert!(updated.done);

        // A new copy should be created with tomorrow's due date
        let tasks = engine.list_tasks("proj").unwrap();
        // There should be 2 tasks now: one completed (daily_task) and one pending (daily_task)
        assert_eq!(tasks.len(), 2);

        let pending_task = tasks.iter().find(|tk| !tk.done).unwrap();
        assert_eq!(pending_task.name, "daily_task");
        assert_eq!(pending_task.recurrence, Some("daily".to_string()));
        let tomorrow = today + chrono::Days::new(1);
        assert_eq!(pending_task.due_date, Some(tomorrow));

        // Subtask should be cloned and set to undone under the new task
        let subtasks = engine.get_subtasks_for_task(pending_task.id).unwrap();
        assert_eq!(subtasks.len(), 1);
        assert_eq!(subtasks[0].name, "sub1");
        assert!(!subtasks[0].done);
        assert_eq!(subtasks[0].due_date, Some(tomorrow));

        // Tag should be cloned
        let tags = engine.get_tags_for_task_by_id(pending_task.id).unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].name, "tag1");
    }

    #[test]
    fn test_task_recurrence_multiple_instances() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();
        // Create a repetitive task (daily)
        let _t = engine
            .create_task(
                "proj",
                "daily_task",
                "desc",
                1,
                Some(today),
                Some("daily".to_string()),
            )
            .unwrap();

        // 1. Complete the first instance
        let updated1 = engine.toggle_done("proj", "daily_task").unwrap();
        assert!(updated1.done);

        // 2. Fetch the newly spawned second instance and complete it too
        let tasks = engine.list_tasks("proj").unwrap();
        assert_eq!(tasks.len(), 2);
        let pending_task = tasks.iter().find(|tk| !tk.done).unwrap();
        assert_eq!(pending_task.name, "daily_task");

        let updated2 = engine.toggle_done_by_id(pending_task.id).unwrap();
        assert!(updated2.done);

        // 3. There should now be 3 tasks: 2 completed and 1 pending
        let tasks = engine.list_tasks("proj").unwrap();
        assert_eq!(tasks.len(), 3);
        let completed_count = tasks.iter().filter(|tk| tk.done).count();
        assert_eq!(completed_count, 2);
        let pending_count = tasks.iter().filter(|tk| !tk.done).count();
        assert_eq!(pending_count, 1);
    }

    #[test]
    fn test_undo_completed_recurring_task_removes_generated_clone() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();

        engine
            .create_task(
                "proj",
                "daily_task",
                "",
                1,
                Some(today),
                Some("daily".to_string()),
            )
            .unwrap();

        // Complete it -> a clone for tomorrow is spawned
        let done_task = engine.toggle_done("proj", "daily_task").unwrap();
        assert!(done_task.done);
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 2);

        // Undoing must succeed: the generated clone is removed again
        let undone = engine.toggle_done_by_id(done_task.id).unwrap();
        assert!(!undone.done);
        assert!(undone.done_at.is_none());

        let tasks = engine.list_tasks("proj").unwrap();
        assert_eq!(tasks.len(), 1);
        assert!(!tasks[0].done);

        // And completing it again spawns a fresh clone as before
        engine.toggle_done_by_id(done_task.id).unwrap();
        let tasks = engine.list_tasks("proj").unwrap();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks.iter().filter(|tk| !tk.done).count(), 1);
    }

    #[test]
    fn test_undo_recurring_task_keeps_edited_clone_and_reports_conflict() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();

        engine
            .create_task(
                "proj",
                "daily_task",
                "",
                1,
                Some(today),
                Some("daily".to_string()),
            )
            .unwrap();

        let done_task = engine.toggle_done("proj", "daily_task").unwrap();

        // User edits tomorrow's clone (rename) -> it is no longer recognized
        // as a generated clone and must be preserved.
        let clone = engine
            .list_tasks("proj")
            .unwrap()
            .into_iter()
            .find(|tk| !tk.done)
            .unwrap();
        engine
            .modify_task_by_id(
                clone.id,
                TaskPatch {
                    done: None,
                    name: Some("renamed_clone".to_string()),
                    description: None,
                    priority: None,
                    due_date: None,
                    recurrence: None,
                },
            )
            .unwrap()
            .unwrap();

        // The user renamed tomorrow's clone, so it is no longer recognizable
        // as a generated clone and must be preserved. Its rename also freed
        // the original name, making the undo legal again.
        let undone = engine.toggle_done_by_id(done_task.id).unwrap();
        assert!(!undone.done);

        let names: Vec<String> = engine
            .list_tasks("proj")
            .unwrap()
            .into_iter()
            .map(|t| t.name)
            .collect();
        assert!(names.contains(&"renamed_clone".to_string()));
        assert!(names.contains(&"daily_task".to_string()));
    }

    #[test]
    fn test_undo_nonrecurring_task_with_pending_duplicate_is_rejected() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();

        engine
            .create_task("proj", "dup", "", 1, Some(today), None)
            .unwrap();
        let first = engine.list_tasks("proj").unwrap()[0].clone();

        // A second task with the same name cannot exist while pending, so
        // complete the first one and sneak a duplicate in under its shadow.
        engine.toggle_done_by_id(first.id).unwrap();
        engine
            .create_task("proj", "dup", "", 1, Some(today), None)
            .unwrap();

        // Undoing now would create two pending 'dup' rows -> rejected with a
        // clear domain error instead of a raw SQLite failure.
        match engine.toggle_done_by_id(first.id) {
            Err(StoreError::TaskNameTaken(name)) => assert_eq!(name, "dup"),
            other => panic!("expected TaskNameTaken, got {:?}", other),
        }
    }

    #[test]
    fn test_copy_task_to_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("src_proj", "source").unwrap();
        engine.create_project("dest_proj", "destination").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();

        // Create a task with all the trimmings.
        let task = engine
            .create_task(
                "src_proj",
                "task1",
                "description",
                1,
                Some(today),
                Some("weekly".to_string()),
            )
            .unwrap();

        // Add tags.
        engine
            .add_tags_to_task("src_proj", "task1", &["tag1", "tag2"])
            .unwrap();

        // Add subtasks.
        engine
            .create_subtask("src_proj", "task1", "sub1", Some(today))
            .unwrap();
        engine
            .create_subtask("src_proj", "task1", "sub2", None)
            .unwrap();

        // Mark one subtask done to verify copy resets it.
        engine
            .toggle_subtask_done("src_proj", "task1", "sub1")
            .unwrap();

        // Copy to dest_proj.
        let copied = engine.copy_task_to_project(task.id, "dest_proj").unwrap();
        assert_eq!(copied.name, "task1");
        assert_eq!(copied.description, "description");
        assert_eq!(copied.priority, 1);
        assert_eq!(copied.due_date, Some(today));
        assert_eq!(copied.recurrence, Some("weekly".to_string()));
        assert!(!copied.done);
        assert_ne!(copied.id, task.id); // Different ID.

        // Original task is untouched.
        let original = engine.list_tasks("src_proj").unwrap();
        assert_eq!(original.len(), 1);
        assert_eq!(original[0].name, "task1");

        // Destination has the copy.
        let dest_tasks = engine.list_tasks("dest_proj").unwrap();
        assert_eq!(dest_tasks.len(), 1);
        assert_eq!(dest_tasks[0].name, "task1");

        // Tags copied.
        let tags = engine.get_tags_for_task_by_id(copied.id).unwrap();
        let mut tag_names: Vec<String> = tags.into_iter().map(|t| t.name).collect();
        tag_names.sort();
        assert_eq!(tag_names, vec!["tag1".to_string(), "tag2".to_string()]);

        // Subtasks copied, all as done = false.
        let subtasks = engine.get_subtasks_for_task(copied.id).unwrap();
        assert_eq!(subtasks.len(), 2);
        assert_eq!(subtasks[0].name, "sub1");
        assert!(!subtasks[0].done); // Reset to false even though source was done.
        assert_eq!(subtasks[0].due_date, Some(today));
        assert_eq!(subtasks[1].name, "sub2");
        assert!(!subtasks[1].done);
        assert_eq!(subtasks[1].due_date, None);
    }

    #[test]
    fn test_copy_task_name_collision() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("src", "source").unwrap();
        engine.create_project("dest", "destination").unwrap();

        let task = engine
            .create_task("src", "task1", "desc", 1, None, None)
            .unwrap();

        // Create a task with the same name in dest.
        engine
            .create_task("dest", "task1", "other", 2, None, None)
            .unwrap();

        // Copy should fail with TaskNameTaken.
        let err = engine.copy_task_to_project(task.id, "dest").unwrap_err();
        assert!(matches!(err, StoreError::TaskNameTaken(_)));
    }

    #[test]
    fn test_copy_task_to_nonexistent_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("src", "source").unwrap();

        let task = engine
            .create_task("src", "task1", "desc", 1, None, None)
            .unwrap();

        let err = engine
            .copy_task_to_project(task.id, "nonexistent")
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound(_)));
    }

    #[test]
    fn test_move_task_to_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("src_proj", "source").unwrap();
        engine.create_project("dest_proj", "destination").unwrap();

        let today = chrono::Local::now()
            .date_naive()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_utc();

        let task = engine
            .create_task(
                "src_proj",
                "task1",
                "description",
                2,
                Some(today),
                Some("daily".to_string()),
            )
            .unwrap();
        let task_id = task.id;

        // Add tags and subtasks.
        engine
            .add_tags_to_task("src_proj", "task1", &["mtag"])
            .unwrap();
        engine
            .create_subtask("src_proj", "task1", "msub", None)
            .unwrap();

        // Move.
        let moved = engine.move_task_to_project(task_id, "dest_proj").unwrap();
        assert_eq!(moved.id, task_id); // Same ID preserved.
        assert_eq!(moved.name, "task1");
        assert_eq!(moved.description, "description");
        assert_eq!(moved.priority, 2);
        assert_eq!(moved.due_date, Some(today));
        assert_eq!(moved.recurrence, Some("daily".to_string()));

        // Source project is now empty.
        let src_tasks = engine.list_tasks("src_proj").unwrap();
        assert_eq!(src_tasks.len(), 0);

        // Destination has the task.
        let dest_tasks = engine.list_tasks("dest_proj").unwrap();
        assert_eq!(dest_tasks.len(), 1);
        assert_eq!(dest_tasks[0].id, task_id);

        // Tags preserved.
        let tags = engine.get_tags_for_task_by_id(task_id).unwrap();
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].name, "mtag");

        // Subtasks preserved.
        let subtasks = engine.get_subtasks_for_task(task_id).unwrap();
        assert_eq!(subtasks.len(), 1);
        assert_eq!(subtasks[0].name, "msub");
    }

    #[test]
    fn test_move_task_name_collision() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("src", "source").unwrap();
        engine.create_project("dest", "destination").unwrap();

        let task = engine
            .create_task("src", "task1", "desc", 1, None, None)
            .unwrap();

        // Create a task with the same name in dest.
        engine
            .create_task("dest", "task1", "other", 2, None, None)
            .unwrap();

        // Move should fail with TaskNameTaken.
        let err = engine.move_task_to_project(task.id, "dest").unwrap_err();
        assert!(matches!(err, StoreError::TaskNameTaken(_)));

        // Source task should remain untouched.
        let src_tasks = engine.list_tasks("src").unwrap();
        assert_eq!(src_tasks.len(), 1);
        assert_eq!(src_tasks[0].name, "task1");
    }

    #[test]
    fn test_move_task_to_nonexistent_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("src", "source").unwrap();

        let task = engine
            .create_task("src", "task1", "desc", 1, None, None)
            .unwrap();

        let err = engine
            .move_task_to_project(task.id, "nonexistent")
            .unwrap_err();
        assert!(matches!(err, StoreError::NotFound(_)));
    }

    #[test]
    fn test_copy_task_to_same_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "source").unwrap();

        let task = engine
            .create_task("proj", "task1", "desc", 1, None, None)
            .unwrap();

        let err = engine.copy_task_to_project(task.id, "proj").unwrap_err();
        assert!(matches!(err, StoreError::CopyToSameProject(_)));

        // No duplicate task was created.
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);
    }

    #[test]
    fn test_move_task_to_same_project_is_noop() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "source").unwrap();

        let task = engine
            .create_task("proj", "task1", "desc", 1, None, None)
            .unwrap();

        let moved = engine.move_task_to_project(task.id, "proj").unwrap();
        assert_eq!(moved.id, task.id);
        assert_eq!(moved.name, "task1");
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);
    }

    #[test]
    fn test_soft_delete_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj1", "desc").unwrap();
        engine
            .create_task("proj1", "t1", "d", 1, None, None)
            .unwrap();

        assert!(engine.delete_project("proj1").unwrap());

        assert_eq!(engine.list_projects().unwrap().len(), 0);
        assert_eq!(engine.project_names().unwrap().len(), 0);

        let deleted = engine.list_deleted_items().unwrap();
        assert_eq!(deleted.len(), 1);
        assert!(
            matches!(&deleted[0], crate::models::DeletedItem::Project { name, .. } if name == "proj1")
        );

        engine.create_project("proj1", "new desc").unwrap();
        assert_eq!(engine.list_projects().unwrap().len(), 1);
    }

    #[test]
    fn test_soft_delete_task() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();

        assert!(engine.delete_task("proj", "t1").unwrap());

        assert_eq!(engine.list_tasks("proj").unwrap().len(), 0);

        let deleted = engine.list_deleted_items().unwrap();
        assert_eq!(deleted.len(), 1);
        assert!(
            matches!(&deleted[0], crate::models::DeletedItem::Task { name, .. } if name == "t1")
        );

        engine
            .create_task("proj", "t1", "d", 2, None, None)
            .unwrap();
    }

    #[test]
    fn test_restore_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj1", "desc").unwrap();
        engine
            .create_task("proj1", "t1", "d", 1, None, None)
            .unwrap();

        let proj = engine.get_project_by_name("proj1").unwrap();
        engine.delete_project("proj1").unwrap();

        engine.restore_project(proj.id).unwrap();

        assert_eq!(engine.list_projects().unwrap().len(), 1);
        assert_eq!(engine.list_tasks("proj1").unwrap().len(), 1);
    }

    #[test]
    fn test_restore_project_name_conflict() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj1", "desc").unwrap();
        let proj = engine.get_project_by_name("proj1").unwrap();
        engine.delete_project("proj1").unwrap();

        engine.create_project("proj1", "new desc").unwrap();

        let err = engine.restore_project(proj.id).unwrap_err();
        assert!(matches!(err, StoreError::RestoreProjectConflict(_)));
    }

    #[test]
    fn test_restore_task() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();

        engine.delete_task_by_id(t.id).unwrap();

        engine.restore_task(t.id).unwrap();
        assert_eq!(engine.list_tasks("proj").unwrap().len(), 1);
    }

    #[test]
    fn test_restore_task_name_conflict() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine.delete_task_by_id(t.id).unwrap();

        engine
            .create_task("proj", "t1", "d", 2, None, None)
            .unwrap();

        let err = engine.restore_task(t.id).unwrap_err();
        assert!(matches!(err, StoreError::RestoreTaskConflict(_)));
    }

    #[test]
    fn test_purge_project() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj1", "desc").unwrap();
        engine
            .create_task("proj1", "t1", "d", 1, None, None)
            .unwrap();
        let proj = engine.get_project_by_name("proj1").unwrap();
        engine.delete_project("proj1").unwrap();

        assert!(engine.purge_project(proj.id).unwrap());

        assert_eq!(engine.list_deleted_items().unwrap().len(), 0);
    }

    #[test]
    fn test_purge_task() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        let t = engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine.delete_task_by_id(t.id).unwrap();

        assert!(engine.purge_task(t.id).unwrap());
        assert_eq!(engine.list_deleted_items().unwrap().len(), 0);
    }

    #[test]
    fn test_soft_delete_does_not_affect_stats() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();
        engine
            .create_task("proj", "t2", "d", 2, None, None)
            .unwrap();

        let stats = engine.project_stats("proj").unwrap();
        assert_eq!(stats.total, 2);

        engine.delete_task("proj", "t1").unwrap();
        let stats = engine.project_stats("proj").unwrap();
        assert_eq!(stats.total, 1);

        let g_stats = engine.global_stats().unwrap();
        assert_eq!(g_stats.total, 1);
    }

    #[test]
    fn test_deleted_project_tasks_not_in_deleted_tasks() {
        let engine = Engine::open(":memory:").unwrap();
        engine.create_project("proj", "desc").unwrap();
        engine
            .create_task("proj", "t1", "d", 1, None, None)
            .unwrap();

        engine.delete_project("proj").unwrap();

        let deleted = engine.list_deleted_items().unwrap();
        assert_eq!(deleted.len(), 1);
        assert!(matches!(
            &deleted[0],
            crate::models::DeletedItem::Project { .. }
        ));
    }
}
