-- Attempts have no individual record_id. Activity needs a specific attempt
-- number, while the review panel needs every attempt for the selected run.
CREATE INDEX attempts_by_run ON workspace_records(
    slug, json_extract(payload,'$.run'), json_extract(payload,'$.number'), position
) WHERE kind='attempts';
