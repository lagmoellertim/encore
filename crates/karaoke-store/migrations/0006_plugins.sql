CREATE TABLE IF NOT EXISTS plugin_state (
    id TEXT PRIMARY KEY NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0,
    manifest_sha256 TEXT NOT NULL,
    command_sha256 TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS plugin_options (
    plugin_id TEXT NOT NULL,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (plugin_id, key)
);
