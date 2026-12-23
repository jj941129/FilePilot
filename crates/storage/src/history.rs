use crate::{Database, HistoryRecord, StorageError};
use rusqlite::Row;

fn history_from_row(row: &Row<'_>) -> rusqlite::Result<HistoryRecord> {
    let target_snapshot_json: Option<String> = row.get(10)?;
    Ok(HistoryRecord {
        id: row.get(0)?,
        task_item_id: row.get(1)?,
        operation_kind: row.get(2)?,
        source_path: row.get(3)?,
        target_path: row.get(4)?,
        status: row.get(5)?,
        error_message: row.get(6)?,
        started_at: row.get(7)?,
        finished_at: row.get(8)?,
        undone_at: row.get(9)?,
        target_snapshot: target_snapshot_json.and_then(|json| serde_json::from_str(&json).ok()),
    })
}

impl Database {
    pub fn list_history(&self) -> Result<Vec<HistoryRecord>, StorageError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(
            "SELECT id, task_item_id, operation_kind, source_path, target_path, status,
                error_message, started_at, finished_at, undone_at, target_snapshot_json
             FROM operation_history ORDER BY started_at DESC LIMIT 200",
        )?;
        let records = statement
            .query_map([], history_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(records)
    }

    pub fn get_history(&self, id: &str) -> Result<HistoryRecord, StorageError> {
        let connection = self.connection()?;
        Ok(connection.query_row(
            "SELECT id, task_item_id, operation_kind, source_path, target_path, status,
                error_message, started_at, finished_at, undone_at, target_snapshot_json
             FROM operation_history WHERE id = ?1",
            [id],
            history_from_row,
        )?)
    }

    pub fn mark_history_undone(&self, id: &str) -> Result<(), StorageError> {
        self.connection()?.execute(
            "UPDATE operation_history SET status = 'undone',
                undone_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?1",
            [id],
        )?;
        Ok(())
    }
}
