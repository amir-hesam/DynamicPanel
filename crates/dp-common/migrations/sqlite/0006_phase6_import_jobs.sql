CREATE TABLE IF NOT EXISTS import_jobs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL, -- 3xui | pasarguard
    status TEXT NOT NULL DEFAULT 'dry_run', -- dry_run | completed | failed | rolled_back
    report_json TEXT NOT NULL,
    staging_dir TEXT NOT NULL,
    snapshot_path TEXT NULL,
    created_at TEXT NOT NULL,
    completed_at TEXT NULL
);
