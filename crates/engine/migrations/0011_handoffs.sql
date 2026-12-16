-- The domain's task-local handoff cap counts both unread and acknowledged
-- messages. Look up only the selected task without copying any handoff body.
CREATE INDEX messages_by_task ON workspace_records(
    slug, json_extract(payload,'$.task'), position
) WHERE kind='messages';
