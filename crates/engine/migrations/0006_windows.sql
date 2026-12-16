-- Scans of the WITHOUT ROWID record table can seek into every large
-- payload even with a covering expression index. Keep list membership
-- separate, with no titles, criteria or private note text.
CREATE TABLE task_summary (
    slug TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'tasks' CHECK(kind='tasks'),
    position INTEGER NOT NULL,
    record_id TEXT NOT NULL,
    done INTEGER NOT NULL CHECK(done IN (0,1)),
    dependencies TEXT NOT NULL,
    PRIMARY KEY(slug,position),
    FOREIGN KEY(slug,kind,position) REFERENCES workspace_records(slug,kind,position)
        ON DELETE CASCADE ON UPDATE CASCADE
) WITHOUT ROWID;

INSERT INTO task_summary(slug,position,record_id,done,dependencies)
    SELECT slug,position,record_id,json_extract(payload,'$.status')='done',
           json_extract(payload,'$.dependencies')
    FROM workspace_records WHERE kind='tasks';

CREATE TRIGGER task_summary_insert AFTER INSERT ON workspace_records
WHEN NEW.kind='tasks'
BEGIN
    INSERT INTO task_summary(slug,position,record_id,done,dependencies)
    VALUES(NEW.slug,NEW.position,NEW.record_id,json_extract(NEW.payload,'$.status')='done',
           json_extract(NEW.payload,'$.dependencies'));
END;

-- Changes to titles or criteria do not dirty the summary.
CREATE TRIGGER task_summary_change AFTER UPDATE OF record_id,payload ON workspace_records
WHEN NEW.kind='tasks'
BEGIN
    UPDATE task_summary
       SET record_id=NEW.record_id, done=json_extract(NEW.payload,'$.status')='done',
           dependencies=json_extract(NEW.payload,'$.dependencies')
     WHERE slug=NEW.slug AND position=NEW.position
       AND (record_id<>NEW.record_id OR done<>(json_extract(NEW.payload,'$.status')='done')
            OR dependencies<>json_extract(NEW.payload,'$.dependencies'));
END;

CREATE INDEX runs_by_task ON workspace_records(
    slug, kind, json_extract(payload,'$.task'), position
) WHERE kind='runs';

-- Count map entries without pulling values such as receipts into memory.
CREATE INDEX field_counts ON workspace_fields(slug, kind);
