CREATE TABLE app_settings (
    key TEXT PRIMARY KEY,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE monitored_directories (
    id TEXT PRIMARY KEY,
    root_path TEXT NOT NULL UNIQUE,
    include_subdirectories INTEGER NOT NULL DEFAULT 0 CHECK (include_subdirectories IN (0, 1)),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    priority INTEGER NOT NULL DEFAULT 0,
    excluded_paths_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE organization_rules (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    position INTEGER NOT NULL,
    config_json TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE tasks (
    id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES tasks(id),
    kind TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN (
        'pending', 'running', 'completed', 'partially_completed', 'failed',
        'skipped', 'cancelled', 'undo_pending', 'undone', 'undo_expired'
    )),
    progress REAL NOT NULL DEFAULT 0 CHECK (progress >= 0 AND progress <= 100),
    payload_json TEXT NOT NULL DEFAULT '{}',
    error_code TEXT,
    error_message TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    started_at TEXT,
    finished_at TEXT
);

CREATE TABLE task_items (
    id TEXT PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    source_path TEXT NOT NULL,
    target_path TEXT,
    status TEXT NOT NULL,
    progress REAL NOT NULL DEFAULT 0 CHECK (progress >= 0 AND progress <= 100),
    error_code TEXT,
    error_message TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    finished_at TEXT
);

CREATE TABLE file_backups (
    id TEXT PRIMARY KEY,
    original_path TEXT NOT NULL,
    backup_path TEXT NOT NULL UNIQUE,
    sha256 TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    expires_at TEXT
);

CREATE TABLE operation_history (
    id TEXT PRIMARY KEY,
    task_item_id TEXT REFERENCES task_items(id),
    operation_kind TEXT NOT NULL,
    source_path TEXT,
    target_path TEXT,
    source_snapshot_json TEXT,
    target_snapshot_json TEXT,
    backup_id TEXT REFERENCES file_backups(id),
    status TEXT NOT NULL,
    error_code TEXT,
    error_message TEXT,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    undo_expires_at TEXT,
    undone_at TEXT
);

CREATE TABLE retry_queue (
    task_item_id TEXT PRIMARY KEY REFERENCES task_items(id) ON DELETE CASCADE,
    attempt INTEGER NOT NULL DEFAULT 0,
    next_retry_at TEXT NOT NULL,
    last_error TEXT NOT NULL
);

CREATE TABLE duplicate_groups (
    id TEXT PRIMARY KEY,
    sha256 TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    file_count INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    UNIQUE (sha256, size_bytes)
);

CREATE TABLE duplicate_members (
    group_id TEXT NOT NULL REFERENCES duplicate_groups(id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    modified_at TEXT,
    keep INTEGER NOT NULL DEFAULT 0 CHECK (keep IN (0, 1)),
    PRIMARY KEY (group_id, path),
    UNIQUE (path)
);

CREATE INDEX idx_tasks_parent_id ON tasks(parent_id);
CREATE INDEX idx_tasks_status ON tasks(status);
CREATE INDEX idx_task_items_task_id ON task_items(task_id);
CREATE INDEX idx_task_items_status ON task_items(status);
CREATE INDEX idx_history_task_item ON operation_history(task_item_id);
CREATE INDEX idx_history_started_at ON operation_history(started_at);
CREATE INDEX idx_retry_next_attempt ON retry_queue(next_retry_at);
CREATE INDEX idx_backups_expiration ON file_backups(expires_at);
