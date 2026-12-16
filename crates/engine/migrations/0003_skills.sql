CREATE TABLE skill_packages (
    slug TEXT NOT NULL REFERENCES spaces(slug),
    digest TEXT NOT NULL,
    payload BLOB NOT NULL,
    PRIMARY KEY(slug,digest)
);
