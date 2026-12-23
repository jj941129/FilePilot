use rusqlite::Connection;
use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use thiserror::Error;

mod directories;
mod history;
mod records;
mod tasks;

pub use records::*;

struct Migration {
    version: u32,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: include_str!("../migrations/0001_initial.sql"),
}];

#[derive(Clone)]
pub struct Database {
    connection: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        Self::new(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self, StorageError> {
        Self::new(Connection::open_in_memory()?)
    }

    fn new(connection: Connection) -> Result<Self, StorageError> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        let database = Self {
            connection: Arc::new(Mutex::new(connection)),
        };
        database.migrate()?;
        Ok(database)
    }

    pub fn schema_version(&self) -> Result<u32, StorageError> {
        let connection = self.connection()?;
        Ok(connection.query_row("PRAGMA user_version", [], |row| row.get(0))?)
    }

    fn migrate(&self) -> Result<(), StorageError> {
        let mut connection = self.connection()?;
        let current_version: u32 =
            connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let latest_version = MIGRATIONS.last().map_or(0, |migration| migration.version);
        if current_version > latest_version {
            return Err(StorageError::UnsupportedVersion(current_version));
        }

        for migration in MIGRATIONS
            .iter()
            .filter(|migration| migration.version > current_version)
        {
            let transaction = connection.transaction()?;
            transaction.execute_batch(migration.sql)?;
            transaction.pragma_update(None, "user_version", migration.version)?;
            transaction.commit()?;
        }
        Ok(())
    }

    fn connection(&self) -> Result<MutexGuard<'_, Connection>, StorageError> {
        self.connection
            .lock()
            .map_err(|_| StorageError::ConnectionPoisoned)
    }
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("the database connection lock is poisoned")]
    ConnectionPoisoned,
    #[error("database schema version {0} is newer than this application supports")]
    UnsupportedVersion(u32),
    #[error("failed to serialize stored data: {0}")]
    Serialization(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_migrations_and_enables_foreign_keys() {
        let database = Database::in_memory().unwrap();
        assert_eq!(database.schema_version().unwrap(), 1);
        let connection = database.connection().unwrap();
        let foreign_keys: u32 = connection
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(foreign_keys, 1);
    }

    #[test]
    fn migrations_are_idempotent() {
        let database = Database::in_memory().unwrap();
        database.migrate().unwrap();
        assert_eq!(database.schema_version().unwrap(), 1);
    }

    #[test]
    fn creates_the_initial_domain_tables() {
        let database = Database::in_memory().unwrap();
        let connection = database.connection().unwrap();
        let table_count: u32 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN (
                    'app_settings', 'monitored_directories', 'organization_rules', 'tasks',
                    'task_items', 'operation_history', 'file_backups', 'retry_queue',
                    'duplicate_groups', 'duplicate_members'
                )",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(table_count, 10);
    }
}
