-- View policy is independent of the business snapshot and survives restore.
CREATE TABLE activity_limits (
    slug TEXT PRIMARY KEY REFERENCES spaces(slug),
    days INTEGER NOT NULL DEFAULT 30 CHECK(days BETWEEN 1 AND 3650),
    entries INTEGER NOT NULL DEFAULT 1000 CHECK(entries BETWEEN 1 AND 5000),
    cleared INTEGER NOT NULL DEFAULT 0 CHECK(cleared >= 0)
);
INSERT INTO activity_limits(slug) SELECT slug FROM spaces;
CREATE TRIGGER activity_defaults AFTER INSERT ON spaces
BEGIN
    INSERT INTO activity_limits(slug) VALUES (NEW.slug);
END;

-- A re-delivered event cannot move the visible history behind a clear or
-- evade the per-workspace cap. Time limits use the injected engine clock.
CREATE VIEW activity_window AS
SELECT s.slug, s.version, l.days, l.entries, l.cleared,
       max(l.cleared, s.version - l.entries) AS floor_version
FROM spaces s JOIN activity_limits l ON s.slug = l.slug;
CREATE TRIGGER activity_trim AFTER INSERT ON activity
BEGIN
    DELETE FROM activity WHERE slug=NEW.slug AND version<=(
        SELECT floor_version FROM activity_window WHERE slug=NEW.slug
    );
END;
DELETE FROM activity WHERE version <= (
    SELECT floor_version FROM activity_window WHERE slug=activity.slug
);
