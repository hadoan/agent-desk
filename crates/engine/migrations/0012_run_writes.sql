-- Production writes need the active set in queue order and the latest
-- successful evidence per direct report. Never index draft or input text.
CREATE INDEX active_runs ON workspace_records(slug, position)
    WHERE kind='runs' AND json_extract(payload,'$.status')
    IN ('queued','manual','running','supervising','retry_wait');
CREATE INDEX manager_results ON workspace_records(
    slug, json_extract(payload,'$.agent'), json_extract(payload,'$.created'), position
) WHERE kind='runs' AND json_extract(payload,'$.status')='succeeded';
CREATE INDEX unfinished_attempts ON workspace_records(slug, position)
    WHERE kind='attempts' AND json_extract(payload,'$.ended') IS NULL;
CREATE INDEX scheduled_membership ON workspace_records(slug, json_extract(payload,'$'))
    WHERE kind='scheduled';
