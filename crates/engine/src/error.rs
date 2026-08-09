use std::fmt;

#[derive(Debug)]
pub enum StoreError {
    NameTaken(String),
    TaskNameTaken(String),
    SubtaskNameTaken(String),
    PendingSubtasks(String),
    CopyToSameProject(String),
    NotFound(String),
    InvalidDueDate(String),
    InvalidRecurrence(String),
    RestoreProjectConflict(String),
    RestoreTaskConflict(String),
    NotDone(String),
    NotArchived(String),
    Db(rusqlite::Error),
}

impl std::error::Error for StoreError {}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::NameTaken(name) => write!(f, "a project named '{}' already exists", name),
            StoreError::TaskNameTaken(name) => {
                write!(f, "a task named '{}' already exists in this project", name)
            }
            StoreError::SubtaskNameTaken(name) => {
                write!(f, "a subtask named '{}' already exists for this task", name)
            }
            StoreError::PendingSubtasks(name) => {
                write!(
                    f,
                    "cannot complete task '{}' because it has pending subtasks",
                    name
                )
            }
            StoreError::CopyToSameProject(name) => {
                write!(f, "cannot copy task '{}' to its current project", name)
            }
            StoreError::NotFound(name) => {
                write!(f, "no project, task or subtask named '{}' was found", name)
            }
            StoreError::InvalidDueDate(msg) => write!(f, "invalid due date: {}", msg),
            StoreError::InvalidRecurrence(msg) => write!(f, "invalid recurrence: {}", msg),
            StoreError::RestoreProjectConflict(name) => write!(
                f,
                "cannot restore: a project named '{}' already exists",
                name
            ),
            StoreError::RestoreTaskConflict(name) => write!(
                f,
                "cannot restore: a task named '{}' already exists in this project",
                name
            ),
            StoreError::NotDone(msg) => write!(f, "{}", msg),
            StoreError::NotArchived(msg) => write!(f, "{}", msg),
            StoreError::Db(e) => write!(f, "database error: {}", e),
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        StoreError::Db(e)
    }
}
