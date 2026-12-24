//! What the Studio and the game ask for.

use axum::body::{Body, to_bytes};
use axum::extract::{ConnectInfo, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use http_body_util::{BodyExt, Limited};
use package::listing::{Claim, Listing, Me, Mine, Page, REASONS, Report, Session, State as Shown};
use package::{ENDING, LARGEST};
use serde::Deserialize;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::time::timeout;

use crate::store::{Account, DAY, Entry, New, PAGE, now};
use crate::{Refused, Review, Shared, Shop, bearer, check, secret, sha};

type Answer<T> = Result<Json<T>, Refused>;
/// Versions that one creator can publish in a day.
const A_DAY: i64 = 30;
/// How long a file may take to arrive.
const UPLOAD: Duration = Duration::from_secs(300);

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/api/adventures", get(browse).post(publish))
        .route("/api/adventures/{id}", get(one).delete(remove))
        .route("/api/adventures/{id}/file", get(file))
        .route("/api/adventures/{id}/map.png", get(map))
        .route("/api/adventures/{id}/reports", post(report))
        .route("/api/adventures/{id}/stars", put(stars))
        .route("/api/me", get(me))
        .route("/api/session", post(claim).delete(sign_out))
        .layer(from_fn(from_anywhere))
}

/// The game and the Studio run in browsers too, on pages of other sites. Nothing
/// here goes by cookies, so any page may ask.
async fn from_anywhere(request: Request, next: Next) -> Response {
    let mut answer = match *request.method() {
        Method::OPTIONS => StatusCode::NO_CONTENT.into_response(),
        _ => next.run(request).await,
    };
    for (name, value) in [
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        (
            header::ACCESS_CONTROL_ALLOW_METHODS,
            "GET, POST, PUT, DELETE",
        ),
        (
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            "authorization, content-type",
        ),
        (header::ACCESS_CONTROL_MAX_AGE, "86400"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        answer
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    answer
}

/// Somebody with a name who may publish and rate.
pub async fn member(shop: &Shop, headers: &HeaderMap) -> Result<Account, Refused> {
    let who = shop.holder(bearer(headers)).await?;
    let who = who.ok_or_else(Refused::stranger)?;
    match who.banned || who.name.is_none() {
        true => Err(Refused::stranger()),
        false => Ok(who),
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Search {
    pub search: String,
    pub by: String,
    pub best: bool,
    pub page: i64,
}

pub async fn found(shop: &Shop, asked: &Search) -> Result<Page, Refused> {
    let Search {
        search,
        by,
        best,
        page,
    } = asked;
    let search: String = search.trim().chars().take(100).collect();
    let mut found = shop.store.browse(&search, by, *best, *page).await?;
    let more = found.len() > PAGE as usize;
    found.truncate(PAGE as usize);
    let listings = found.into_iter().map(|e| e.mine.listing).collect();
    Ok(Page { listings, more })
}

async fn browse(State(shop): State<Shared>, Query(asked): Query<Search>) -> Answer<Page> {
    found(&shop, &asked).await.map(Json)
}

async fn one(
    State(shop): State<Shared>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Answer<Listing> {
    let who = shop.holder(bearer(&headers)).await?;
    let entry = shop.seen(id, who.as_ref()).await?;
    Ok(Json(entry.mine.listing))
}

/// The latest version, as a file.
pub async fn package(shop: &Shop, entry: Entry) -> Result<Response, Refused> {
    let bytes = shop.store.read_file(&entry.file).await?;
    shop.store.downloaded(entry.mine.listing.id).await?;
    let plain = |c: char| match c.is_ascii_alphanumeric() {
        true => c.to_ascii_lowercase(),
        false => '-',
    };
    let name: String = entry.mine.listing.name.chars().map(plain).collect();
    let name = format!("attachment; filename=\"{name}.{ENDING}\"");
    let headers = [
        (header::CONTENT_TYPE, "application/zip".to_string()),
        (header::CONTENT_DISPOSITION, name),
    ];
    Ok((headers, bytes).into_response())
}

async fn file(
    State(shop): State<Shared>,
    Path(id): Path<i64>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Result<Response, Refused> {
    shop.turn("download", shop.asker(&headers, from), 300)?;
    let who = shop.holder(bearer(&headers)).await?;
    let entry = shop.seen(id, who.as_ref()).await?;
    package(&shop, entry).await
}

pub async fn picture(shop: &Shop, entry: &Entry) -> Result<Response, Refused> {
    let bytes = shop.store.read_picture(&entry.file).await?;
    let headers = [
        (header::CONTENT_TYPE, "image/png"),
        (header::CACHE_CONTROL, "private, max-age=600"),
    ];
    Ok((headers, bytes).into_response())
}

async fn map(
    State(shop): State<Shared>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<Response, Refused> {
    let who = shop.holder(bearer(&headers)).await?;
    picture(&shop, &shop.seen(id, who.as_ref()).await?).await
}

/// Anybody may report, and without signing in.
pub async fn take_report(shop: &Shop, id: i64, report: &Report) -> Result<(), Refused> {
    if !REASONS.contains(&report.why.as_str()) {
        return Err(Refused::because("Choose what is wrong with it."));
    }
    let words: String = report
        .words
        .trim()
        .chars()
        .take(package::listing::WORDS)
        .collect();
    shop.store.report(id, &report.why, &words).await
}

async fn report(
    State(shop): State<Shared>,
    Path(id): Path<i64>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(report): Json<Report>,
) -> Result<StatusCode, Refused> {
    shop.turn("report", shop.asker(&headers, from), 10)?;
    shop.seen(id, None).await?;
    take_report(&shop, id, &report).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn rate(shop: &Shop, id: i64, who: &Account, stars: i32) -> Result<(), Refused> {
    let entry = shop.seen(id, None).await?;
    if entry.account == who.id {
        return Err(Refused::because("Others rate what you made."));
    }
    match (1..=5).contains(&stars) {
        true => shop.store.rate(id, who.id, stars).await,
        false => Err(Refused::because("Give it one to five stars.")),
    }
}

#[derive(Deserialize)]
pub struct Stars {
    pub stars: i32,
}

async fn stars(
    State(shop): State<Shared>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(given): Json<Stars>,
) -> Result<StatusCode, Refused> {
    let who = member(&shop, &headers).await?;
    rate(&shop, id, &who, given.stars).await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn me(State(shop): State<Shared>, headers: HeaderMap) -> Answer<Me> {
    let who = member(&shop, &headers).await?;
    let mine = shop.store.of(who.id).await?;
    Ok(Json(Me {
        name: who.name.unwrap_or_default(),
        mine: mine.into_iter().map(|e| e.mine).collect(),
    }))
}

/// 202 while the person has not signed in yet.
async fn claim(
    State(shop): State<Shared>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(claim): Json<Claim>,
) -> Result<Response, Refused> {
    shop.turn("claim", shop.asker(&headers, from), 2_000)?;
    match shop.store.claim(&sha(claim.secret.as_bytes())).await? {
        None => Ok(StatusCode::ACCEPTED.into_response()),
        Some(who) => {
            let token = secret();
            shop.store.session(&sha(token.as_bytes()), who).await?;
            Ok(Json(Session { token }).into_response())
        }
    }
}

async fn sign_out(State(shop): State<Shared>, headers: HeaderMap) -> Result<StatusCode, Refused> {
    if let Some(token) = bearer(&headers) {
        shop.store.sign_out(&sha(token.as_bytes())).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_own(shop: &Shop, id: i64, who: &Account) -> Result<(), Refused> {
    let entry = shop.seen(id, Some(who)).await?;
    match entry.account == who.id {
        true => shop.store.remove(id).await,
        false => Err(Refused::nothing()),
    }
}

async fn remove(
    State(shop): State<Shared>,
    Path(id): Path<i64>,
    headers: HeaderMap,
) -> Result<StatusCode, Refused> {
    let who = member(&shop, &headers).await?;
    remove_own(&shop, id, &who).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Of {
    /// The adventure that this is a newer version of.
    of: Option<i64>,
}

/// Who publishes, and the version before, unless they may not.
async fn may_publish(
    shop: &Shop,
    headers: &HeaderMap,
    of: Option<i64>,
) -> Result<(Account, Option<Entry>), Refused> {
    let who = member(shop, headers).await?;
    let before = match of {
        None => None,
        Some(id) => Some(shop.seen(id, Some(&who)).await?),
    };
    if before.as_ref().is_some_and(|b| b.account != who.id) {
        return Err(Refused::nothing());
    }
    if shop.store.published_since(who.id, now() - DAY).await? >= A_DAY {
        return Err(Refused::because(
            "That is enough for one day. Go on tomorrow.",
        ));
    }
    Ok((who, before))
}

/// Lets a file arrive without keeping it. Who still sends one does not hear why
/// it is refused.
async fn let_pass(body: Body) {
    let mut body = Limited::new(body, LARGEST);
    let all = async { while let Some(Ok(_)) = body.frame().await {} };
    let _ = timeout(UPLOAD, all).await;
}

/// The file is checked and written anew, with its author and version in it, so
/// that nothing is passed on that the game would not read.
async fn publish(
    State(shop): State<Shared>,
    Query(Of { of }): Query<Of>,
    request: Request<Body>,
) -> Answer<Mine> {
    let (who, before) = match may_publish(&shop, request.headers(), of).await {
        Ok(may) => may,
        Err(refused) => {
            let_pass(request.into_body()).await;
            return Err(refused);
        }
    };
    let bytes = timeout(UPLOAD, to_bytes(request.into_body(), LARGEST)).await;
    let bytes = bytes.ok().and_then(Result::ok);
    let bytes =
        bytes.ok_or_else(|| Refused::because("The file did not arrive whole, or is too large."))?;
    let working = shop.checks.acquire().await;
    let working = working.map_err(|e| Refused::inside(e.to_string()))?;
    let number = before.as_ref().map_or(1, |b| b.mine.listing.version + 1);
    let author = who.name.clone().unwrap_or_default();
    let checked = tokio::task::spawn_blocking(move || {
        let mut package = check::check(&bytes)?;
        package.adventure.author = author;
        package.adventure.version = number;
        let picture = check::picture(&package.adventure).ok_or("Its map cannot be drawn.")?;
        let bytes = package.write()?;
        Ok::<_, String>((package.adventure, bytes, picture))
    });
    let checked = checked.await.map_err(|e| Refused::inside(e.to_string()))?;
    let (adventure, bytes, picture) = checked.map_err(Refused::because)?;
    drop(working);

    let trust = shop.store.trust(who.id).await?;
    let looked_at = match shop.config.review {
        Review::Nothing => trust >= 0,
        Review::Newcomers => trust > 0,
        Review::Everything => false,
    };
    let state = match looked_at {
        true => Shown::Shown,
        false => Shown::Waiting,
    };
    let new = New {
        name: adventure.name.trim(),
        about: adventure.description.trim(),
        licence: adventure.licence.trim(),
        bytes,
        picture,
        state,
    };
    let id = shop.store.publish(who.id, of, number, new).await?;
    let entry = shop.seen(id, Some(&who)).await?;
    Ok(Json(entry.mine))
}
