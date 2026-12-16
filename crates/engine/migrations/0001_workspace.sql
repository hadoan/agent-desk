CREATE TABLE spaces (
 slug TEXT PRIMARY KEY, version INTEGER NOT NULL, snapshot TEXT NOT NULL CHECK(json_valid(snapshot))
);
CREATE TABLE audit (
 correlation TEXT PRIMARY KEY, slug TEXT NOT NULL REFERENCES spaces(slug), actor TEXT NOT NULL,
 action TEXT NOT NULL, at INTEGER NOT NULL, version INTEGER NOT NULL, delivered INTEGER NOT NULL DEFAULT 0,
 UNIQUE(slug,version)
);
CREATE INDEX undelivered ON audit(delivered) WHERE delivered=0;
