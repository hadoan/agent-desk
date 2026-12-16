CREATE TABLE activity (
    correlation TEXT PRIMARY KEY REFERENCES audit(correlation),
    slug TEXT NOT NULL, version INTEGER NOT NULL, action TEXT NOT NULL,
    actor TEXT NOT NULL, at INTEGER NOT NULL
);
CREATE INDEX activity_history ON activity(slug,version DESC);
UPDATE audit SET delivered=0;
