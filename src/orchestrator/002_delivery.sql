-- Single owner. The journal binds a PR to one approved assignment and base.
CREATE TABLE delivery (
    identity TEXT PRIMARY KEY REFERENCES issue(identity),
    journal TEXT NOT NULL
);
PRAGMA user_version=2;
