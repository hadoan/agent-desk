-- Old rows remain valid until a successful large write promotes them.
CREATE TABLE workspace_layout (
    slug TEXT PRIMARY KEY REFERENCES spaces(slug) ON DELETE CASCADE,
    counts TEXT NOT NULL CHECK(json_valid(counts)),
    task_base INTEGER NOT NULL CHECK(task_base > 0),
    task_safe INTEGER NOT NULL CHECK(task_safe IN (0,1)),
    idle INTEGER NOT NULL CHECK(idle IN (0,1)),
    paused INTEGER NOT NULL CHECK(paused IN (0,1))
);
CREATE TABLE workspace_records (
    slug TEXT NOT NULL REFERENCES workspace_layout(slug) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    position INTEGER NOT NULL CHECK(position >= 0),
    record_id TEXT NOT NULL,
    payload TEXT NOT NULL CHECK(json_valid(payload)),
    revision INTEGER NOT NULL CHECK(revision > 0),
    PRIMARY KEY(slug,kind,position)
) WITHOUT ROWID;
CREATE INDEX record_identity ON workspace_records(slug,kind,record_id);
CREATE INDEX record_changes ON workspace_records(slug,kind,revision);
CREATE TABLE workspace_fields (
    slug TEXT NOT NULL REFERENCES workspace_layout(slug) ON DELETE CASCADE,
    kind TEXT NOT NULL,
    field TEXT NOT NULL,
    payload TEXT NOT NULL CHECK(json_valid(payload)),
    revision INTEGER NOT NULL CHECK(revision > 0),
    PRIMARY KEY(slug,kind,field)
) WITHOUT ROWID;
