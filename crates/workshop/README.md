# The workshop

Where people publish adventures and find each other's. It is one program, a Postgres
database and a folder of files. Reading needs no account. People sign in with
Optimistic Tanuki, and while that is down they can still look, download and play.

## Try it here

```sh
docker run --rm -d --name jank-workshop-db -e POSTGRES_PASSWORD=postgres \
  -p 127.0.0.1:55432:5432 postgres:17-alpine
DATABASE_URL=postgres://postgres:postgres@127.0.0.1:55432/postgres \
WORKSHOP_ADDRESS=http://127.0.0.1:8787 WORKSHOP_FILES=target/workshop-files \
WORKSHOP_TRY_OUT=1 cargo run -p workshop
```

`WORKSHOP_TRY_OUT=1` lets anyone sign in under any name, so it refuses to listen to
other computers. Then start the game or the Studio with the same address:

```sh
JANK_WORKSHOP=http://127.0.0.1:8787 cargo run -p studio
JANK_WORKSHOP=http://127.0.0.1:8787 cargo run -p app
```

Set `JANK_WORKSHOP` while building to put the address in for good, which the web and
Android builds need. Without an address neither shows a Workshop button.

## Run it for others

1. Register the workshop in Optimistic Tanuki as a public OAuth client called `jank-city`,
   which may return to `https://YOUR-ADDRESS/api/auth/ot/callback`.
2. Copy `.env.example` to `.env` in this folder and fill it in.
3. Run `docker compose up -d --build` in this folder.
4. Put a web server with https in front of `127.0.0.1:8787`. It must add the visitor's
   address to `X-Forwarded-For`, and accept uploads of 32 MB.
5. Back up both volumes, `database` and `files`. Neither is any use without the other.

A moderator is named by account id in `WORKSHOP_MODERATORS`, and finds the reports and
whatever waits to be let through at `/moderation`.

## Test it

```sh
WORKSHOP_TEST_DATABASE=postgres://postgres:postgres@127.0.0.1:55432 cargo test -p workshop
```

Each test makes a database of its own there and drops it afterwards.
