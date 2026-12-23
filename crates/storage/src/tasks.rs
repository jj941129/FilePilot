use crate::{Database, NewOperation, StorageError, TaskRecord};
use filepilot_core::TaskId;
use rusqlite::Row;

fn task_from_row(row: &Row<'_>) -> rusqlite::Result<TaskRecord> {
    Ok(TaskRecord {
        id: row.get(0)?,
        kind: row.get(1)?,
        status: row.get(2)?,
        progress: row.get(3)?,
        error_message: row.get(4)?,
        created_at: row.get(5)?,
        finished_at: row.get(6)?,
        total_items: row.get(7)?,
        completed_items: row.get(8)?,
        failed_items: row.get(9)?,
    })
}

impl Database {
    pub fn create_task(&self, kind: &str) -> Result<String, StorageError> {
        let id = TaskId::new().to_string();
        self.connection()?.execute(
            "INSERT INTO tasks (id, kind, status, started_at)
             VALUES (?1, ?2, 'running', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            rusqlite::params![id, kind],
        )?;
        Ok(id)
    }

    pub fn finish_task(
        &self,
        id: &str,
        status: &str,
        error_message: Option<&str>,
    ) -> Result<(), StorageError> {
        self.connection()?.execute(
            "UPDATE tasks SET status = ?2, progress = 100, error_message = ?3,
                finished_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
            rusqlite::params![id, status, error_message],
        )?;
        Ok(())
    }

    pub fn finish_scan_task(
        &self,
        id: &str,
        status: &str,
        progress: f64,
        total_items: u32,
        failed_items: u32,
        error_message: Option<&str>,
    ) -> Result<(), StorageError> {
        let payload = serde_json::json!({
            "totalItems": total_items,
            "completedItems": total_items,
            "failedItems": failed_items,
        })
        .to_string();
        self.connection()?.execute(
            "UPDATE tasks SET status = ?2, progress = ?5, error_message = ?3,
                payload_json = ?4, finished_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE id = ?1",
            rusqlite::params![id, status, error_message, payload, progress],
        )?;
        Ok(())
    }

    pub fn cancel_interrupted_scan_tasks(&self) -> Result<usize, StorageError> {
        let updated = self.connection()?.execute(
            "UPDATE tasks SET status = 'cancelled',
                error_message = '应用已退出，上次扫描被中断。',
                finished_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             WHERE kind = 'file_scan' AND status IN ('pending', 'running')",
            [],
        )?;
        Ok(updated)
    }

    pub fn record_operation(&self, operation: NewOperation) -> Result<String, StorageError> {
        let mut connection = self.connection()?;
        let transaction = connection.transaction()?;
        let item_id = TaskId::new().to_string();
        let history_id = TaskId::new().to_string();
        transaction.execute(
            "INSERT INTO task_items (
                id, task_id, source_path, target_path, status, progress, error_message, finished_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, 100, ?6, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            rusqlite::params![
                item_id,
                operation.task_id,
                operation.source_path,
                operation.target_path,
                operation.status,
                operation.error_message
            ],
        )?;
        let source_snapshot = operation
            .source_snapshot
            .map(|snapshot| serde_json::to_string(&snapshot))
            .transpose()
            .map_err(|error| StorageError::Serialization(error.to_string()))?;
        let target_snapshot = operation
            .target_snapshot
            .map(|snapshot| serde_json::to_string(&snapshot))
            .transpose()
            .map_err(|error| StorageError::Serialization(error.to_string()))?;
        transaction.execute(
            "INSERT INTO operation_history (
                id, task_item_id, operation_kind, source_path, target_path,
                source_snapshot_json, target_snapshot_json, status, error_message,
                started_at, finished_at
             ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
             )",
            rusqlite::params![
                history_id,
                item_id,
                operation.operation_kind,
                operation.source_path,
                operation.target_path,
                source_snapshot,
                target_snapshot,
                operation.status,
                operation.error_message
            ],
        )?;
        transaction.commit()?;
        Ok(history_id)
    }

    pub fn list_tasks(&self) -> Result<Vec<TaskRecord>, StorageError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT t.id, t.kind, t.status, t.progress, t.error_message, t.created_at, t.finished_at,
                CASE WHEN COUNT(items.id) = 0 THEN COALESCE(json_extract(t.payload_json, '$.totalItems'), 0) ELSE COUNT(items.id) END,
                CASE WHEN COUNT(items.id) = 0 THEN COALESCE(json_extract(t.payload_json, '$.completedItems'), 0) ELSE COALESCE(SUM(CASE WHEN items.status = 'completed' THEN 1 ELSE 0 END), 0) END,
                CASE WHEN COUNT(items.id) = 0 THEN COALESCE(json_extract(t.payload_json, '$.failedItems'), 0) ELSE COALESCE(SUM(CASE WHEN items.status IN ('failed', 'partially_completed') THEN 1 ELSE 0 END), 0) END
             FROM tasks t LEFT JOIN task_items items ON items.task_id = t.id
             GROUP BY t.id ORDER BY t.created_at DESC LIMIT 100",
        )?;
        let records = statement
            .query_map([], task_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(records)
    }
}
