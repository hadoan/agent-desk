-- Keep unread counts and alert identities separate from handoff bodies.
-- The compact order index also serves arbitrary offsets across both states.
CREATE TABLE message_summary (
    slug TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'messages' CHECK(kind='messages'),
    position INTEGER NOT NULL,
    record_id TEXT NOT NULL,
    ack INTEGER NOT NULL CHECK(ack IN (0,1)),
    PRIMARY KEY(slug,position),
    FOREIGN KEY(slug,kind,position) REFERENCES workspace_records(slug,kind,position)
        ON DELETE CASCADE ON UPDATE CASCADE
) WITHOUT ROWID;

INSERT INTO message_summary(slug,position,record_id,ack)
    SELECT slug,position,record_id,json_extract(payload,'$.ack')
    FROM workspace_records WHERE kind='messages';

CREATE INDEX message_order ON message_summary(slug,ack,position);

CREATE TRIGGER message_summary_insert AFTER INSERT ON workspace_records
WHEN NEW.kind='messages'
BEGIN
    INSERT INTO message_summary(slug,position,record_id,ack)
    VALUES(NEW.slug,NEW.position,NEW.record_id,json_extract(NEW.payload,'$.ack'));
END;

CREATE TRIGGER message_summary_change AFTER UPDATE OF record_id,payload ON workspace_records
WHEN NEW.kind='messages'
BEGIN
    UPDATE message_summary SET record_id=NEW.record_id, ack=json_extract(NEW.payload,'$.ack')
    WHERE slug=NEW.slug AND position=NEW.position
      AND (record_id<>NEW.record_id OR ack<>json_extract(NEW.payload,'$.ack'));
END;

DROP INDEX dashboard_messages;
