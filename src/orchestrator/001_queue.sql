-- Only the foreground supervisor writes this local database. Issue identity
-- is tenant/UUID. Inputs, prompts, draft text and accepted values stay in Flow.
CREATE TABLE issue (
    identity TEXT PRIMARY KEY,
    ticket TEXT NOT NULL UNIQUE,
    owner TEXT NOT NULL,
    route TEXT NOT NULL,
    revision TEXT NOT NULL,
    base TEXT NOT NULL,
    contract TEXT NOT NULL,
    status TEXT NOT NULL,
    blocker TEXT,
    generation INTEGER NOT NULL DEFAULT 0,
    paused INTEGER NOT NULL DEFAULT 0,
    canceled INTEGER NOT NULL DEFAULT 0,
    launches INTEGER NOT NULL DEFAULT 0,
    launch_limit INTEGER NOT NULL,
    retries INTEGER NOT NULL DEFAULT 0,
    retry_limit INTEGER NOT NULL,
    retry_at INTEGER,
    heartbeat INTEGER,
    progress INTEGER,
    snapshot TEXT,
    last_failure TEXT,
    repeats INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE execution (
    id INTEGER PRIMARY KEY,
    identity TEXT NOT NULL REFERENCES issue(identity),
    generation INTEGER NOT NULL CHECK(generation > 0),
    state TEXT NOT NULL CHECK(state IN ('starting','running','stopping','lost','holding','review','finished')),
    pid INTEGER,
    UNIQUE(identity,generation)
);
CREATE UNIQUE INDEX one_live_owner ON execution(identity) WHERE state <> 'finished';
CREATE TABLE reservation (
    repository TEXT NOT NULL,
    scope TEXT NOT NULL,
    execution_id INTEGER NOT NULL REFERENCES execution(id),
    PRIMARY KEY(repository,scope)
);
CREATE TABLE invocation (
    execution_id INTEGER NOT NULL REFERENCES execution(id),
    invocation_id TEXT NOT NULL,
    request_fingerprint TEXT NOT NULL,
    task TEXT NOT NULL,
    role TEXT,
    agent TEXT NOT NULL,
    version TEXT NOT NULL,
    mode TEXT NOT NULL,
    profile TEXT NOT NULL,
    policy TEXT NOT NULL,
    decision TEXT NOT NULL CHECK(decision IN ('granted','denied')),
    charged INTEGER NOT NULL CHECK(charged IN (0,1)),
    started INTEGER,
    deadline INTEGER,
    outcome TEXT,
    finished INTEGER,
    PRIMARY KEY(execution_id,invocation_id),
    CHECK(decision='granted' OR charged=0)
);
CREATE TABLE approval (
    request TEXT PRIMARY KEY,
    execution_id INTEGER NOT NULL REFERENCES execution(id),
    fingerprint TEXT NOT NULL,
    task TEXT NOT NULL,
    expires INTEGER NOT NULL,
    state TEXT NOT NULL,
    actor INTEGER
);
CREATE TABLE event (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    identity TEXT NOT NULL REFERENCES issue(identity),
    generation INTEGER NOT NULL,
    at INTEGER NOT NULL,
    kind TEXT NOT NULL,
    task TEXT,
    actor INTEGER,
    reason TEXT
);
CREATE INDEX recent_events ON event(identity,id);
CREATE TABLE outbox (
    identity TEXT NOT NULL REFERENCES issue(identity),
    generation INTEGER NOT NULL,
    snapshot TEXT NOT NULL,
    base TEXT NOT NULL,
    head TEXT NOT NULL,
    state TEXT NOT NULL,
    PRIMARY KEY(identity,head,snapshot)
);
PRAGMA user_version=1;
