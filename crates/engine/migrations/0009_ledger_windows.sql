-- Leave amounts as serialized unsigned integers for Rust's u128 totals.
-- A hold remains outstanding independently of its month of origin.
CREATE INDEX ledger_outstanding ON workspace_fields(slug)
    WHERE kind='entries' AND json_extract(payload,'$.charge') IN ('Reserved','Unknown');

CREATE INDEX ledger_settled ON workspace_fields(slug,json_extract(payload,'$.month'))
    WHERE kind='entries' AND json_type(payload,'$.charge.Settled') IS NOT NULL;

-- A role with only historical or released entries still inherits limits.
CREATE INDEX ledger_agent ON workspace_fields(slug,json_extract(payload,'$.agent'))
    WHERE kind='entries';
