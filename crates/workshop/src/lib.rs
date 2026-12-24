//! The workshop: where creators publish their adventures and players find them.
//!
//! Programs talk to `/api`, with a token of their own, and people to the pages,
//! with a cookie. What each may do is the same.

#![forbid(unsafe_code)]

mod api;
mod check;
mod pages;
mod store;
mod tanuki;

use axum::Router;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use package::listing::{Refusal, State as Shown};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

use store::{Account, Entry, Hash, Store};
pub use tanuki::Tanuki;

/// Who signs people in.
#[derive(Clone, Debug)]
pub enum Login {
    Tanuki(Tanuki),
    /// Whoever somebody says they are. Only for trying the workshop out, on a
    /// computer that nobody else reaches.
    TryOut,
}

/// What a moderator sees before anybody else does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Review {
    Nothing,
    /// What creators publish until something of theirs was let through.
    Newcomers,
    Everything,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub database: String,
    pub files: PathBuf,
    /// The address that people know this service by, without a slash at the end.
    pub address: String,
    pub login: Login,
    /// What the login service calls the moderators.
    pub moderators: Vec<String>,
    pub review: Review,
    /// Whether a proxy in front says who asks. Else that could be made up.
    pub proxied: bool,
    /// How to reach whoever runs this, for the page of rules.
    pub contact: String,
}

pub struct Shop {
    config: Config,
    store: Store,
    /// Checking an adventure is heavy work.
    checks: Semaphore,
    turns: Mutex<HashMap<(&'static str, IpAddr), Turn>>,
}

type Shared = Arc<Shop>;
/// When somebody's hour began, and how often they asked in it.
type Turn = (Instant, u32);

/// Why something was not done, in words for whoever asked.
#[derive(Debug)]
pub struct Refused(StatusCode, String);

impl Refused {
    fn because(problem: impl Into<String>) -> Self {
        Self(StatusCode::UNPROCESSABLE_ENTITY, problem.into())
    }

    fn nothing() -> Self {
        Self(StatusCode::NOT_FOUND, "There is no such adventure.".into())
    }

    fn stranger() -> Self {
        Self(StatusCode::UNAUTHORIZED, "Sign in first.".into())
    }

    fn away(problem: &str) -> Self {
        Self(StatusCode::BAD_GATEWAY, problem.into())
    }

    /// What went wrong is for whoever runs this.
    fn inside(problem: String) -> Self {
        eprintln!("ERROR: {problem}");
        let words = "Something went wrong here. Try again later.";
        Self(StatusCode::INTERNAL_SERVER_ERROR, words.into())
    }
}

impl From<sqlx::Error> for Refused {
    fn from(e: sqlx::Error) -> Self {
        Self::inside(e.to_string())
    }
}

/// As the programs are told it. The pages put it on a page.
impl IntoResponse for Refused {
    fn into_response(self) -> Response {
        (self.0, axum::Json(Refusal { problem: self.1 })).into_response()
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

fn sha(bytes: &[u8]) -> Hash {
    Sha256::digest(bytes).to_vec()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Hash> {
    let whole = text.len() == 64 && text.bytes().all(|b| b.is_ascii_hexdigit());
    let byte = |i| u8::from_str_radix(&text[i..i + 2], 16).ok();
    whole.then(|| (0..64).step_by(2).filter_map(byte).collect())
}

/// Nobody guesses it.
fn secret() -> String {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("the system has random numbers");
    hex(&bytes)
}

/// For a part of an address.
fn escape(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b.into());
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl Shop {
    fn is_moderator(&self, who: &Account) -> bool {
        !who.banned && self.config.moderators.contains(&who.subject)
    }

    /// The account that a session token belongs to.
    async fn holder(&self, token: Option<String>) -> Result<Option<Account>, Refused> {
        match token {
            None => Ok(None),
            Some(token) => self.store.who(&sha(token.as_bytes())).await,
        }
    }

    /// The adventure, if this person may see it.
    async fn seen(&self, id: i64, who: Option<&Account>) -> Result<Entry, Refused> {
        let found = self.store.one(id).await?;
        let (entry, banned) = found.ok_or_else(Refused::nothing)?;
        let open = entry.mine.state == Shown::Shown && !banned;
        let inside = |a: &Account| a.id == entry.account || self.is_moderator(a);
        match open || who.is_some_and(inside) {
            true => Ok(entry),
            false => Err(Refused::nothing()),
        }
    }

    fn asker(&self, headers: &HeaderMap, from: SocketAddr) -> IpAddr {
        let told = headers.get_all("x-forwarded-for").iter().next_back();
        // The last one is what the proxy itself saw.
        let told = told.and_then(|v| v.to_str().ok()?.rsplit(',').next()?.trim().parse().ok());
        match self.config.proxied {
            true => told.unwrap_or(from.ip()),
            false => from.ip(),
        }
    }

    /// Refuses whoever does this too often in an hour.
    fn turn(&self, what: &'static str, who: IpAddr, most: u32) -> Result<(), Refused> {
        const HOUR: Duration = Duration::from_secs(3_600);
        let Ok(mut turns) = self.turns.lock() else {
            return Err(Refused::inside("a lock was poisoned".into()));
        };
        if turns.len() > 50_000 {
            turns.retain(|_, (begun, _)| begun.elapsed() < HOUR);
        }
        let turn = turns.entry((what, who)).or_insert((Instant::now(), 0));
        if turn.0.elapsed() >= HOUR {
            *turn = (Instant::now(), 0);
        }
        turn.1 += 1;
        match turn.1 > most {
            true => Err(Refused(
                StatusCode::TOO_MANY_REQUESTS,
                "That was too often. Try again in an hour.".into(),
            )),
            false => Ok(()),
        }
    }
}

fn bearer(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    Some(value.strip_prefix("Bearer ")?.to_string())
}

/// Opens what is kept, and makes the service.
pub async fn shop(config: Config) -> Result<Router, Refused> {
    let store = Store::open(&config.database, config.files.clone()).await?;
    let sweeper = store.clone();
    tokio::spawn(async move {
        let mut hourly = tokio::time::interval(Duration::from_secs(3_600));
        loop {
            hourly.tick().await;
            // It has told of the trouble, and the next hour is another chance.
            let _ = sweeper.sweep().await;
        }
    });
    let shop = Arc::new(Shop {
        config,
        store,
        checks: Semaphore::new(2),
        turns: Mutex::default(),
    });
    let pages = pages::guarded(pages::routes(), shop.clone());
    Ok(api::routes().merge(pages).with_state(shop))
}
