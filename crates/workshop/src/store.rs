//! Everything that is kept: rows in Postgres, and the files of adventures in a
//! folder, each named by what is in it.

use package::listing::{Listing, Mine, State};
use sqlx::postgres::{PgPool, PgPoolOptions, PgRow};
use sqlx::{Row, query, query_scalar};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Refused;

pub type Kept<T> = Result<T, Refused>;
pub type Hash = Vec<u8>;

/// Listings on one page.
pub const PAGE: i64 = 20;
const HOUR: i64 = 3_600;
pub const DAY: i64 = 24 * HOUR;

pub fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_secs() as i64)
}

#[derive(Clone)]
pub struct Store {
    db: PgPool,
    files: PathBuf,
}

#[derive(Clone, Debug)]
pub struct Account {
    pub id: i64,
    pub subject: String,
    /// None until they have chosen one.
    pub name: Option<String>,
    pub banned: bool,
}

/// A listing with what only its author and moderators are told.
#[derive(Clone, Debug)]
pub struct Entry {
    pub mine: Mine,
    pub account: i64,
    /// What its latest file is called.
    pub file: String,
}

pub struct Reported {
    pub why: String,
    pub words: String,
    pub made: i64,
    pub adventure: i64,
    pub name: String,
    pub author: String,
}

pub struct Decision {
    pub made: i64,
    pub moderator: String,
    pub what: String,
    pub about: String,
    pub why: String,
}

/// An adventure about to be kept.
pub struct New<'a> {
    pub name: &'a str,
    pub about: &'a str,
    pub licence: &'a str,
    pub bytes: Vec<u8>,
    /// Its map, as a PNG.
    pub picture: Vec<u8>,
    pub state: State,
}

fn word(state: State) -> &'static str {
    match state {
        State::Waiting => "waiting",
        State::Shown => "shown",
        State::Down => "down",
    }
}

fn account(row: PgRow) -> Account {
    Account {
        id: row.get("id"),
        subject: row.get("subject"),
        name: row.get("name"),
        banned: row.get("banned"),
    }
}

fn entry(row: PgRow) -> Entry {
    let state = match row.get("state") {
        "shown" => State::Shown,
        "waiting" => State::Waiting,
        _ => State::Down,
    };
    Entry {
        account: row.get("account"),
        file: row.get("file"),
        mine: Mine {
            state,
            why: row.get("why"),
            listing: Listing {
                id: row.get("id"),
                name: row.get("name"),
                author: row.get("author"),
                about: row.get("about"),
                licence: row.get("licence"),
                version: row.get("number"),
                size: row.get("size"),
                downloads: row.get("downloads"),
                ratings: row.get("ratings"),
                stars: row.get("stars"),
            },
        },
    }
}

/// Each adventure with its latest version. A `where` and an order follow.
macro_rules! entries {
    ($rest:literal) => {
        concat!(
            "select a.*, c.name as author, v.number, v.file, v.size,
                (select count(*) from stars s where s.adventure = a.id) as ratings,
                (select coalesce(sum(s.stars), 0) from stars s where s.adventure = a.id) as stars
             from adventures a
             join accounts c on c.id = a.account
             join lateral (select * from versions v where v.adventure = a.id
                           order by number desc limit 1) v on true ",
            $rest
        )
    };
}

impl Store {
    pub async fn open(database: &str, files: PathBuf) -> Kept<Self> {
        std::fs::create_dir_all(&files)
            .map_err(|e| Refused::inside(format!("{}: {e}", files.display())))?;
        let db = PgPoolOptions::new().max_connections(10);
        let db = db.connect(database).await?;
        sqlx::raw_sql(include_str!("schema.sql"))
            .execute(&db)
            .await?;
        Ok(Self { db, files })
    }

    /// Forgets what ran out.
    pub async fn sweep(&self) -> Kept<()> {
        for table in [
            "delete from arrivals where expires < $1",
            "delete from apps where expires < $1",
            "delete from sessions where expires < $1",
        ] {
            query(table).bind(now()).execute(&self.db).await?;
        }
        Ok(())
    }

    // ---- People ----

    pub async fn arrive(&self, state: &Hash, verifier: &str, app: Option<Hash>) -> Kept<()> {
        query("insert into arrivals values ($1, $2, $3, $4)")
            .bind(state)
            .bind(verifier)
            .bind(app)
            .bind(now() + HOUR / 2)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    /// Each arrival counts once.
    pub async fn arrived(&self, state: &Hash) -> Kept<Option<(String, Option<Hash>)>> {
        let row = query("delete from arrivals where state = $1 and expires > $2 returning *")
            .bind(state)
            .bind(now())
            .fetch_optional(&self.db)
            .await?;
        Ok(row.map(|r| (r.get("verifier"), r.get("app"))))
    }

    /// The account of whom the login service calls this, made now if there is none.
    pub async fn account_of(&self, subject: &str) -> Kept<Account> {
        let row = query(
            "insert into accounts (subject, joined) values ($1, $2)
             on conflict (subject) do update set subject = excluded.subject returning *",
        )
        .bind(subject)
        .bind(now())
        .fetch_one(&self.db)
        .await?;
        Ok(account(row))
    }

    pub async fn session(&self, token: &Hash, who: i64) -> Kept<()> {
        query("insert into sessions values ($1, $2, $3)")
            .bind(token)
            .bind(who)
            .bind(now() + 90 * DAY)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn who(&self, token: &Hash) -> Kept<Option<Account>> {
        let row = query(
            "select c.* from accounts c join sessions s on s.account = c.id
             where s.token = $1 and s.expires > $2",
        )
        .bind(token)
        .bind(now())
        .fetch_optional(&self.db)
        .await?;
        Ok(row.map(account))
    }

    pub async fn sign_out(&self, token: &Hash) -> Kept<()> {
        query("delete from sessions where token = $1")
            .bind(token)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    /// The app that has this secret may have a session for this account.
    pub async fn let_app_in(&self, secret: &Hash, who: i64) -> Kept<()> {
        query("insert into apps values ($1, $2, $3) on conflict do nothing")
            .bind(secret)
            .bind(who)
            .bind(now() + 600)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn claim(&self, secret: &Hash) -> Kept<Option<i64>> {
        let who =
            query_scalar("delete from apps where secret = $1 and expires > $2 returning account");
        let who = who.bind(secret).bind(now()).fetch_optional(&self.db);
        Ok(who.await?)
    }

    /// A name is chosen once, because adventures go by it.
    pub async fn call(&self, who: i64, name: &str) -> Kept<()> {
        let called = query("update accounts set name = $2 where id = $1 and name is null")
            .bind(who)
            .bind(name)
            .execute(&self.db)
            .await;
        match called {
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                Err(Refused::because("Somebody has that name already."))
            }
            Err(e) => Err(e.into()),
            Ok(done) if done.rows_affected() == 0 => {
                Err(Refused::because("You have a name already."))
            }
            Ok(_) => Ok(()),
        }
    }

    pub async fn named(&self, name: &str) -> Kept<Option<Account>> {
        let row = query("select * from accounts where lower(name) = lower($1)");
        let row = row.bind(name).fetch_optional(&self.db).await?;
        Ok(row.map(account))
    }

    /// Everything of theirs goes. Of somebody banned, what the login service calls
    /// them stays, or they could begin again at once.
    pub async fn leave(&self, who: &Account) -> Kept<()> {
        let mut deed = self.db.begin().await?;
        let files: Vec<String> = query_scalar(
            "select file from versions v join adventures a on a.id = v.adventure
             where a.account = $1",
        )
        .bind(who.id)
        .fetch_all(&mut *deed)
        .await?;
        for table in [
            "delete from adventures where account = $1",
            "delete from stars where account = $1",
            "delete from sessions where account = $1",
            "delete from apps where account = $1",
            "update accounts set name = null where id = $1",
            "delete from accounts where id = $1 and not banned",
        ] {
            query(table).bind(who.id).execute(&mut *deed).await?;
        }
        deed.commit().await?;
        self.drop_files(files).await
    }

    pub async fn ban(&self, who: i64, banned: bool) -> Kept<()> {
        query("update accounts set banned = $2 where id = $1")
            .bind(who)
            .bind(banned)
            .execute(&self.db)
            .await?;
        if banned {
            query("delete from sessions where account = $1")
                .bind(who)
                .execute(&self.db)
                .await?;
        }
        Ok(())
    }

    // ---- Adventures ----

    /// Those that anybody may see, of authors who are not banned.
    pub async fn browse(
        &self,
        search: &str,
        author: &str,
        best: bool,
        page: i64,
    ) -> Kept<Vec<Entry>> {
        // So that these mean themselves.
        let search = search.replace('\\', "\\\\");
        let search = search.replace('%', "\\%").replace('_', "\\_");
        let rows = query(entries!(
            "where a.state = 'shown' and not c.banned
               and (a.name ilike $1 or a.about ilike $1 or c.name ilike $1)
               and ($2 = '' or lower(c.name) = lower($2))
             order by case when $3 then
                 -- As if five people had also given it three stars, so that one
                 -- friend with five is not the best there is.
                 (select (coalesce(sum(s.stars), 0) + 15.0) / (count(*) + 5)
                  from stars s where s.adventure = a.id) end desc nulls last,
                a.updated desc, a.id desc
             limit $4 offset $5"
        ))
        .bind(format!("%{search}%"))
        .bind(author)
        .bind(best)
        .bind(PAGE + 1)
        .bind(page.clamp(0, 10_000) * PAGE)
        .fetch_all(&self.db)
        .await?;
        Ok(rows.into_iter().map(entry).collect())
    }

    pub async fn one(&self, id: i64) -> Kept<Option<(Entry, bool)>> {
        let row = query(entries!("where a.id = $1"));
        let row = row.bind(id).fetch_optional(&self.db).await?;
        let Some(found) = row.map(entry) else {
            return Ok(None);
        };
        let banned = query_scalar("select banned from accounts where id = $1");
        let banned = banned.bind(found.account).fetch_one(&self.db).await?;
        Ok(Some((found, banned)))
    }

    pub async fn of(&self, who: i64) -> Kept<Vec<Entry>> {
        let rows = query(entries!("where a.account = $1 order by a.updated desc"));
        let rows = rows.bind(who).fetch_all(&self.db).await?;
        Ok(rows.into_iter().map(entry).collect())
    }

    pub async fn waiting(&self) -> Kept<Vec<Entry>> {
        let rows = query(entries!(
            "where a.state = 'waiting' and not c.banned order by a.updated limit 100"
        ));
        let rows = rows.fetch_all(&self.db).await?;
        Ok(rows.into_iter().map(entry).collect())
    }

    /// Number, size and time of each version, newest first.
    pub async fn versions(&self, id: i64) -> Kept<Vec<(i32, i64, i64)>> {
        let rows = query("select * from versions where adventure = $1 order by number desc");
        let rows = rows.bind(id).fetch_all(&self.db).await?;
        let version = |r: PgRow| (r.get("number"), r.get("size"), r.get("published"));
        Ok(rows.into_iter().map(version).collect())
    }

    /// How many versions they published since then.
    pub async fn published_since(&self, who: i64, since: i64) -> Kept<i64> {
        let n = query_scalar(
            "select count(*) from versions v join adventures a on a.id = v.adventure
             where a.account = $1 and v.published > $2",
        );
        Ok(n.bind(who).bind(since).fetch_one(&self.db).await?)
    }

    /// What the moderators think of somebody: 0 before they saw anything, 1 if
    /// they let the last thing through, and -1 if they took it down.
    pub async fn trust(&self, who: i64) -> Kept<i32> {
        let trust = query_scalar("select trust from accounts where id = $1");
        Ok(trust.bind(who).fetch_one(&self.db).await?)
    }

    /// Keeps it as version `number` of `of`, or as a new adventure. `number` must
    /// be the next one, or somebody else was quicker.
    pub async fn publish(&self, who: i64, of: Option<i64>, number: i32, new: New<'_>) -> Kept<i64> {
        let file = crate::hex(&crate::sha(&new.bytes));
        let size = new.bytes.len() as i64;
        // First, so that a row never names a file that is not there.
        self.write_file(self.path(&file), new.bytes).await?;
        self.write_file(self.picture(&file), new.picture).await?;
        let mut deed = self.db.begin().await?;
        let id = match of {
            None => query_scalar(
                "insert into adventures (account, name, about, licence, state, updated, created)
                 values ($1, $2, $3, $4, $5, $6, $6) returning id",
            ),
            Some(_) => query_scalar(
                "update adventures set name = $2, about = $3, licence = $4, state = $5,
                    updated = $6, why = '' where account = $1 and id = $7 returning id",
            ),
        };
        let id = id.bind(who).bind(new.name).bind(new.about);
        let mut id = id.bind(new.licence).bind(word(new.state)).bind(now());
        if let Some(of) = of {
            id = id.bind(of);
        }
        let id: Result<Option<i64>, _> = id.fetch_optional(&mut *deed).await;
        let id = match id {
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                return Err(Refused::because(
                    "You have another adventure of that name. Publish this as a new version of it, or change the name.",
                ));
            }
            id => id?.ok_or_else(Refused::nothing)?,
        };
        let kept = query("insert into versions values ($1, $2, $3, $4, $5)")
            .bind(id)
            .bind(number)
            .bind(&file)
            .bind(size)
            .bind(now())
            .execute(&mut *deed)
            .await;
        match kept {
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                return Err(Refused::because(
                    "It is being published somewhere else at the same time.",
                ));
            }
            kept => kept?,
        };
        deed.commit().await?;
        Ok(id)
    }

    pub async fn remove(&self, id: i64) -> Kept<()> {
        let files = query_scalar("select file from versions where adventure = $1");
        let files: Vec<String> = files.bind(id).fetch_all(&self.db).await?;
        let gone = query("delete from adventures where id = $1");
        gone.bind(id).execute(&self.db).await?;
        self.drop_files(files).await
    }

    /// What a moderator decided. It also counts for what its author does next.
    pub async fn judge(&self, id: i64, state: State, why: &str) -> Kept<()> {
        query(
            "with judged as (
                 update adventures set state = $2, why = $3 where id = $1 returning account
             ) update accounts set trust = case $2 when 'shown' then 1 else -1 end
             where id in (select account from judged)",
        )
        .bind(id)
        .bind(word(state))
        .bind(why)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn downloaded(&self, id: i64) -> Kept<()> {
        let more = query("update adventures set downloads = downloads + 1 where id = $1");
        more.bind(id).execute(&self.db).await?;
        Ok(())
    }

    pub async fn rate(&self, id: i64, who: i64, stars: i32) -> Kept<()> {
        query(
            "insert into stars values ($1, $2, $3)
             on conflict (adventure, account) do update set stars = excluded.stars",
        )
        .bind(id)
        .bind(who)
        .bind(stars)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn rated(&self, id: i64, who: i64) -> Kept<Option<i32>> {
        let stars = query_scalar("select stars from stars where adventure = $1 and account = $2");
        let stars = stars.bind(id).bind(who).fetch_optional(&self.db);
        Ok(stars.await?)
    }

    // ---- Moderation ----

    pub async fn report(&self, id: i64, why: &str, words: &str) -> Kept<()> {
        query("insert into reports (adventure, why, words, made) values ($1, $2, $3, $4)")
            .bind(id)
            .bind(why)
            .bind(words)
            .bind(now())
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn reports(&self) -> Kept<Vec<Reported>> {
        let rows = query(
            "select r.*, a.name, c.name as author from reports r
             join adventures a on a.id = r.adventure join accounts c on c.id = a.account
             where not r.closed order by r.made limit 100",
        );
        let rows = rows.fetch_all(&self.db).await?;
        let reported = |r: PgRow| Reported {
            why: r.get("why"),
            words: r.get("words"),
            made: r.get("made"),
            adventure: r.get("adventure"),
            name: r.get("name"),
            author: r.get("author"),
        };
        Ok(rows.into_iter().map(reported).collect())
    }

    /// All that were made about it so far.
    pub async fn close_reports(&self, adventure: i64) -> Kept<()> {
        let closed = query("update reports set closed = true where adventure = $1");
        closed.bind(adventure).execute(&self.db).await?;
        Ok(())
    }

    pub async fn decide(&self, moderator: &str, what: &str, about: &str, why: &str) -> Kept<()> {
        query(
            "insert into decisions (made, moderator, what, about, why)
             values ($1, $2, $3, $4, $5)",
        )
        .bind(now())
        .bind(moderator)
        .bind(what)
        .bind(about)
        .bind(why)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn decisions(&self) -> Kept<Vec<Decision>> {
        let rows = query("select * from decisions order by id desc limit 50");
        let rows = rows.fetch_all(&self.db).await?;
        let decision = |r: PgRow| Decision {
            made: r.get("made"),
            moderator: r.get("moderator"),
            what: r.get("what"),
            about: r.get("about"),
            why: r.get("why"),
        };
        Ok(rows.into_iter().map(decision).collect())
    }

    // ---- Files ----

    fn path(&self, file: &str) -> PathBuf {
        self.files.join(format!("{file}.city"))
    }

    fn picture(&self, file: &str) -> PathBuf {
        self.files.join(format!("{file}.png"))
    }

    /// Its name says what is in it, so one that is there already is the same.
    async fn write_file(&self, path: PathBuf, bytes: Vec<u8>) -> Kept<()> {
        let beside = path.with_extension(crate::secret());
        beside_work(move || {
            if path.exists() {
                return Ok(());
            }
            std::fs::write(&beside, bytes)?;
            std::fs::rename(&beside, &path)
        })
        .await
    }

    pub async fn read_file(&self, file: &str) -> Kept<Vec<u8>> {
        let path = self.path(file);
        beside_work(move || std::fs::read(path)).await
    }

    pub async fn read_picture(&self, file: &str) -> Kept<Vec<u8>> {
        let path = self.picture(file);
        beside_work(move || std::fs::read(path)).await
    }

    /// Two adventures may be the same file.
    async fn drop_files(&self, files: Vec<String>) -> Kept<()> {
        for file in files {
            let used = query_scalar("select exists (select from versions where file = $1)");
            let used: bool = used.bind(&file).fetch_one(&self.db).await?;
            for path in [self.path(&file), self.picture(&file)] {
                if !used && path.exists() {
                    beside_work(move || std::fs::remove_file(path)).await?;
                }
            }
        }
        Ok(())
    }
}

/// Disks are slow, and must not keep the others waiting.
async fn beside_work<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Kept<T> {
    let done = tokio::task::spawn_blocking(work).await;
    let done = done.map_err(|e| Refused::inside(e.to_string()))?;
    done.map_err(|e| Refused::inside(e.to_string()))
}
