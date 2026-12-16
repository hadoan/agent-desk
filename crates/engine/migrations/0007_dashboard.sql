-- Membership only. Do not copy drafts, receipts or message text. SQLite
-- updates the indexes on decision, acknowledgement, restore and deletion.
CREATE INDEX dashboard_messages ON workspace_records(slug, position)
    WHERE kind='messages' AND json_extract(payload,'$.ack')=0;

CREATE INDEX dashboard_reviews ON workspace_records(slug, position)
    WHERE kind='runs' AND (json_extract(payload,'$.decision')='pending'
                          OR json_extract(payload,'$.status')='manual');

-- Group failed candidates by task, then use runs_by_task to check whether
-- a later attempt of any status has superseded the last failure.
CREATE INDEX dashboard_failures ON workspace_records(
    slug, json_extract(payload,'$.task'), position
) WHERE kind='runs' AND json_extract(payload,'$.status')='failed';
