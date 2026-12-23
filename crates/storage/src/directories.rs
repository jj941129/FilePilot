use crate::{Database, DirectoryRecord, StorageError, WorkspaceCounts};
use filepilot_core::TaskId;
use rusqlite::{OptionalExtension, Row};
use std::path::Path;

fn directory_from_row(row: &Row<'_>) -> rusqlite::Result<DirectoryRecord> {
    Ok(DirectoryRecord {
        id: row.get(0)?,
        root_path: row.get(1)?,
        include_subdirectories: row.get(2)?,
        enabled: row.get(3)?,
        created_at: row.get(4)?,
    })
}

impl Database {
    pub fn authorize_directory(
        &self,
        root: &Path,
        include_subdirectories: bool,
    ) -> Result<DirectoryRecord, StorageError> {
        let connection = self.connection()?;
        let id = TaskId::new().to_string();
        connection.execute(
            "INSERT INTO monitored_directories (id, root_path, include_subdirectories)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(root_path) DO UPDATE SET
                include_subdirectories = excluded.include_subdirectories,
                enabled = 1",
            rusqlite::params![id, root.to_string_lossy(), include_subdirectories],
        )?;
        Ok(connection.query_row(
            "SELECT id, root_path, include_subdirectories, enabled, created_at
             FROM monitored_directories WHERE root_path = ?1",
            [root.to_string_lossy()],
            directory_from_row,
        )?)
    }

    pub fn list_directories(&self) -> Result<Vec<DirectoryRecord>, StorageError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, root_path, include_subdirectories, enabled, created_at
             FROM monitored_directories ORDER BY priority DESC, created_at ASC",
        )?;
        let records = statement
            .query_map([], directory_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(records)
    }

    pub fn remove_directory(&self, id: &str) -> Result<(), StorageError> {
        self.connection()?
            .execute("DELETE FROM monitored_directories WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn save_organization_output(&self, root: &Path) -> Result<(), StorageError> {
        let root = root.to_string_lossy().into_owned();
        let value = serde_json::to_string(&root)
            .map_err(|error| StorageError::Serialization(error.to_string()))?;
        self.connection()?.execute(
            "INSERT INTO app_settings (key, value_json, updated_at)
             VALUES ('organization.output_root', ?1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
             ON CONFLICT(key) DO UPDATE SET
                value_json = excluded.value_json,
                updated_at = excluded.updated_at",
            [value],
        )?;
        Ok(())
    }

    pub fn organization_output(&self) -> Result<Option<String>, StorageError> {
        let connection = self.connection()?;
        let value: Option<String> = connection
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = 'organization.output_root'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        value
            .map(|value| {
                serde_json::from_str(&value)
                    .map_err(|error| StorageError::Serialization(error.to_string()))
            })
            .transpose()
    }

    pub fn save_auto_organize(&self, enabled: bool) -> Result<(), StorageError> {
        let value = serde_json::to_string(&enabled)
            .map_err(|error| StorageError::Serialization(error.to_string()))?;
        self.connection()?.execute(
            "INSERT INTO app_settings (key, value_json, updated_at)
             VALUES ('organization.auto_organize', ?1, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
             ON CONFLICT(key) DO UPDATE SET
                value_json = excluded.value_json,
                updated_at = excluded.updated_at",
            [value],
        )?;
        Ok(())
    }

    pub fn auto_organize_enabled(&self) -> Result<bool, StorageError> {
        let connection = self.connection()?;
        let value: Option<String> = connection
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = 'organization.auto_organize'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        value
            .map(|value| {
                serde_json::from_str(&value)
                    .map_err(|error| StorageError::Serialization(error.to_string()))
            })
            .transpose()
            .map(|enabled| enabled.unwrap_or(false))
    }

    pub fn workspace_counts(&self) -> Result<WorkspaceCounts, StorageError> {
        let connection = self.connection()?;
        Ok(WorkspaceCounts {
            monitored_directories: connection.query_row(
                "SELECT COUNT(*) FROM monitored_directories WHERE enabled = 1",
                [],
                |row| row.get(0),
            )?,
            today_organized_items: connection.query_row(
                "SELECT COUNT(*) FROM operation_history
                 WHERE operation_kind IN ('move', 'move_directory') AND status = 'completed'
                 AND date(started_at, 'localtime') = date('now', 'localtime')",
                [],
                |row| row.get(0),
            )?,
            active_tasks: connection.query_row(
                "SELECT COUNT(*) FROM tasks WHERE status IN ('pending', 'running', 'undo_pending')",
                [],
                |row| row.get(0),
            )?,
            completed_tasks: connection.query_row(
                "SELECT COUNT(*) FROM tasks WHERE status IN ('completed', 'partially_completed', 'undone')",
                [],
                |row| row.get(0),
            )?,
            recoverable_operations: connection.query_row(
                "SELECT COUNT(*) FROM operation_history
                 WHERE status = 'completed' AND undone_at IS NULL AND operation_kind = 'move'",
                [],
                |row| row.get(0),
            )?,
        })
    }
}
