-- Run at every start, so everything here must bear being run again. Times are
-- seconds since 1970. Secrets are kept only as their SHA-256.

create table if not exists accounts (
    id bigserial primary key,
    -- What the login service calls them. Nothing else is known about them.
    subject text not null unique,
    name text,
    joined bigint not null,
    -- 1 once a moderator let something of theirs through, and -1 once one took
    -- something down, until the next is let through. It outlives the adventure.
    trust int not null default 0,
    banned bool not null default false
);
create unique index if not exists accounts_by_name on accounts (lower(name));

-- A sign-in that has gone to the login service and not come back.
create table if not exists arrivals (
    state bytea primary key,
    verifier text not null,
    app bytea,
    expires bigint not null
);

-- An app that waits for its person to sign in, in a browser.
create table if not exists apps (
    secret bytea primary key,
    account bigint not null references accounts on delete cascade,
    expires bigint not null
);

create table if not exists sessions (
    token bytea primary key,
    account bigint not null references accounts on delete cascade,
    expires bigint not null
);

create table if not exists adventures (
    id bigserial primary key,
    account bigint not null references accounts on delete cascade,
    name text not null,
    about text not null,
    licence text not null,
    -- 'waiting', 'shown' or 'down'
    state text not null,
    -- Why it is down.
    why text not null default '',
    created bigint not null,
    updated bigint not null,
    downloads bigint not null default 0
);
create unique index if not exists adventures_by_name on adventures (account, lower(name));

create table if not exists versions (
    adventure bigint not null references adventures on delete cascade,
    number int not null,
    file text not null,
    size bigint not null,
    published bigint not null,
    primary key (adventure, number)
);
create index if not exists versions_by_file on versions (file);

create table if not exists stars (
    adventure bigint not null references adventures on delete cascade,
    account bigint not null references accounts on delete cascade,
    stars int not null check (stars between 1 and 5),
    primary key (adventure, account)
);

create table if not exists reports (
    id bigserial primary key,
    adventure bigint not null references adventures on delete cascade,
    why text not null,
    words text not null,
    made bigint not null,
    closed bool not null default false
);

-- What moderators did. It outlives what it is about.
create table if not exists decisions (
    id bigserial primary key,
    made bigint not null,
    moderator text not null,
    what text not null,
    about text not null,
    why text not null
);
