//! The pages for people: finding adventures, signing in, and moderating.

use axum::extract::{ConnectInfo, Form, Path, Query, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Router, extract::rejection::QueryRejection};
use maud::{DOCTYPE, Html, html};
use package::listing::{Listing, Mine, REASONS, Report, State as Shown, WORDS, code};
use serde::Deserialize;
use std::net::SocketAddr;

use crate::api::{self, Search, Stars};
use crate::store::{Account, now};
use crate::{Login, Refused, Review, Shared, Shop, escape, secret, sha, unhex};

const SESSION: &str = "jank";
/// Which arrival this browser waits for.
const ARRIVAL: &str = "jank-arrival";

/// A page, or why there is none.
type Seen = Result<Response, Page>;

/// A refusal, on a page.
struct Page(Refused);

impl From<Refused> for Page {
    fn from(refused: Refused) -> Self {
        Self(refused)
    }
}

impl IntoResponse for Page {
    fn into_response(self) -> Response {
        let Refused(status, words) = self.0;
        let body = html! {
            h1 { (words) }
            p {
                @if status == StatusCode::UNAUTHORIZED { a href="/sign-in" { "Sign in" } " or " }
                a href="/" { "see all adventures" } "."
            }
        };
        (status, page("Not done", None, body)).into_response()
    }
}

pub fn routes() -> Router<Shared> {
    Router::new()
        .route("/", get(browse))
        .route("/style.css", get(style))
        .route("/a/{id}", get(adventure))
        .route("/a/{id}/file", get(file))
        .route("/a/{id}/map.png", get(map))
        .route("/a/{id}/report", post(report))
        .route("/a/{id}/stars", post(stars))
        .route("/a/{id}/remove", post(remove))
        .route("/sign-in", get(sign_in))
        .route("/try-out", post(try_out))
        .route("/api/auth/ot/callback", get(come_back))
        .route("/name", get(ask_name).post(name))
        .route("/let-in", get(ask_let_in).post(let_in))
        .route("/me", get(me))
        .route("/sign-out", post(sign_out))
        .route("/leave", post(leave))
        .route("/rules", get(rules))
        .route("/moderation", get(moderation).post(judge))
}

/// What every page needs to be safe. Only this service's own pages may send its
/// forms, as the browser tells where a form was.
pub fn guarded(routes: Router<Shared>, shop: Shared) -> Router<Shared> {
    routes.layer(from_fn_with_state(shop, guard))
}

async fn guard(State(shop): State<Shared>, request: Request, next: Next) -> Response {
    let origin = request.headers().get(header::ORIGIN);
    let ours = origin.is_some_and(|o| o.as_bytes() == shop.config.address.as_bytes());
    if *request.method() == Method::POST && !ours {
        let words = "That did not come from a page of this workshop.";
        return Page(Refused(StatusCode::FORBIDDEN, words.into())).into_response();
    }
    let mut answer = next.run(request).await;
    for (name, value) in [
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; style-src 'self'; img-src 'self'; form-action 'self'; \
             base-uri 'none'; frame-ancestors 'none'",
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "same-origin"),
    ] {
        answer
            .headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    let headers = answer.headers_mut();
    if !headers.contains_key(header::CACHE_CONTROL) {
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    answer
}

fn page(title: &str, who: Option<&Account>, body: Html) -> Html {
    let name = who.and_then(|w| w.name.as_deref());
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { (title) " - Cradle of Cities Workshop" }
                link rel="stylesheet" href="/style.css";
            }
            body {
                header {
                    strong { a href="/" { "Cradle of Cities Workshop" } }
                    a href="/rules" { "Rules" }
                    @match name {
                        Some(name) => a href="/me" { (name) },
                        None => a href="/sign-in" { "Sign in" },
                    }
                }
                main { (body) }
            }
        }
    }
}

async fn style() -> impl IntoResponse {
    let headers = [
        (header::CONTENT_TYPE, "text/css; charset=utf-8"),
        (header::CACHE_CONTROL, "public, max-age=3600"),
    ];
    (headers, include_str!("style.css"))
}

// ---- Cookies ----

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let all = headers.get_all(header::COOKIE).iter();
    let mut all = all
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'));
    let found = all.find_map(|c| c.trim().strip_prefix(name)?.strip_prefix('='));
    found.map(String::from)
}

fn set_cookie(shop: &Shop, name: &str, value: &str, seconds: i64) -> (header::HeaderName, String) {
    let secure = match shop.config.address.starts_with("https:") {
        true => "; Secure",
        false => "",
    };
    let cookie =
        format!("{name}={value}; Path=/; Max-Age={seconds}; HttpOnly; SameSite=Lax{secure}");
    (header::SET_COOKIE, cookie)
}

/// Whoever is signed in here, with a name or not yet.
async fn visitor(shop: &Shop, headers: &HeaderMap) -> Result<Option<Account>, Refused> {
    let who = shop.holder(cookie(headers, SESSION)).await?;
    Ok(who.filter(|w| !w.banned))
}

async fn member(shop: &Shop, headers: &HeaderMap) -> Result<Account, Refused> {
    let who = visitor(shop, headers).await?;
    let who = who.filter(|w| w.name.is_some());
    who.ok_or_else(Refused::stranger)
}

// ---- Finding ----

fn stars_of(l: &Listing) -> String {
    match l.rating() {
        None => "not rated yet".into(),
        Some(r) => format!("{}.{} of 5 stars, from {}", r / 10, r % 10, l.ratings),
    }
}

fn megabytes(bytes: i64) -> String {
    let tenths = (bytes * 10 / (1024 * 1024)).max(1);
    format!("{}.{} MB", tenths / 10, tenths % 10)
}

fn days_ago(then: i64) -> String {
    match (now() - then) / (24 * 3_600) {
        0 => "today".into(),
        1 => "yesterday".into(),
        n => format!("{n} days ago"),
    }
}

async fn browse(
    State(shop): State<Shared>,
    headers: HeaderMap,
    asked: Result<Query<Search>, QueryRejection>,
) -> Seen {
    let asked = asked.map(|q| q.0).unwrap_or_default();
    let who = visitor(&shop, &headers).await?;
    let found = api::found(&shop, &asked).await?;
    let to = |page: i64| {
        let (search, by) = (escape(&asked.search), escape(&asked.by));
        format!("/?search={search}&by={by}&best={}&page={page}", asked.best)
    };
    let title = match asked.by.is_empty() {
        true => "Adventures".to_string(),
        false => format!("Adventures by {}", asked.by),
    };
    let body = html! {
        h1 { (title) }
        form.row method="get" action="/" role="search" {
            input type="search" name="search" value=(asked.search) aria-label="Search" placeholder="Search";
            @if !asked.by.is_empty() { input type="hidden" name="by" value=(asked.by); }
            select name="best" aria-label="Order" {
                option value="false" selected[!asked.best] { "Newest first" }
                option value="true" selected[asked.best] { "Best first" }
            }
            button { "Show" }
        }
        @if found.listings.is_empty() { p { "There is nothing here yet." } }
        ul.grid {
            @for l in &found.listings {
                li.card {
                    a href=(format!("/a/{}", l.id)) tabindex="-1" aria-hidden="true" {
                        img src=(format!("/a/{}/map.png", l.id)) alt="" width="640" height="320" loading="lazy";
                    }
                    div {
                        h2 { a href=(format!("/a/{}", l.id)) { (l.name) } }
                        p.quiet { "by " (l.author) ", " (stars_of(l)) }
                    }
                }
            }
        }
        p.row {
            @if asked.page > 0 { a href=(to(asked.page - 1)) { "Back" } }
            @if found.more { a href=(to(asked.page + 1)) { "More" } }
        }
    };
    Ok(page(&title, who.as_ref(), body).into_response())
}

async fn adventure(State(shop): State<Shared>, Path(id): Path<i64>, headers: HeaderMap) -> Seen {
    let who = visitor(&shop, &headers).await?;
    let entry = shop.seen(id, who.as_ref()).await?;
    let versions = shop.store.versions(id).await?;
    let Mine {
        listing: l,
        state,
        why,
    } = &entry.mine;
    let named = who.as_ref().filter(|w| w.name.is_some());
    let own = who.as_ref().is_some_and(|w| w.id == entry.account);
    let given = match named {
        Some(w) => shop.store.rated(id, w.id).await?,
        None => None,
    };
    let at = |rest: &str| format!("/a/{id}/{rest}");
    let body = html! {
        h1 { (l.name) }
        p.quiet {
            "by " a href=(format!("/?by={}", escape(&l.author))) { (l.author) }
            ", " (stars_of(l)) ", downloaded " (l.downloads) " times"
        }
        (standing(*state, why))
        img.map src=(at("map.png")) alt="Its map" width="640" height="320";
        p.about { (l.about) }
        p { a.button href=(at("file")) { "Download, " (megabytes(l.size)) } }
        p.quiet { "Open the file in the game, or in the Studio. Licence: " (l.licence) "." }
        @if named.is_some() && !own && *state == Shown::Shown {
            h2 { "Rate it" }
            form.row method="post" action=(at("stars")) {
                select name="stars" aria-label="Stars" {
                    @for n in (1..=5).rev() {
                        option value=(n) selected[given == Some(n)] {
                            (n) @if n == 1 { " star" } @else { " stars" }
                        }
                    }
                }
                button { @if given.is_some() { "Change" } @else { "Rate" } }
            }
        }
        h2 { "Versions" }
        ul {
            @for (number, _, published) in &versions {
                li { "Version " (number) ", " (days_ago(*published)) }
            }
        }
        @if own {
            h2 { "Remove it" }
            details {
                summary { "Remove " (l.name) " and all its versions" }
                form method="post" action=(at("remove")) {
                    p { "This cannot be undone. Players who have it keep it." }
                    button { "Remove it for good" }
                }
            }
        } @else if *state == Shown::Shown {
            h2 { "Is something wrong with it?" }
            details {
                summary { "Report it to the moderators" }
                form method="post" action=(at("report")) {
                    select name="why" aria-label="What is wrong" {
                        @for why in REASONS { option { (why) } }
                    }
                    textarea name="words" rows="3" maxlength=(WORDS) aria-label="More about it" placeholder="More about it, if you like" {}
                    button { "Report" }
                }
            }
        }
    };
    Ok(page(&l.name, who.as_ref(), body).into_response())
}

/// What its author and the moderators should know.
fn standing(state: Shown, why: &str) -> Html {
    html! {
        @match state {
            Shown::Shown => {},
            Shown::Waiting => p { strong { "Waiting for a moderator. " } "Nobody else sees it yet." },
            Shown::Down => p.bad {
                strong { "A moderator took it down: " } (why)
                " A new version goes to the moderators first."
            },
        }
    }
}

async fn file(
    State(shop): State<Shared>,
    Path(id): Path<i64>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Seen {
    shop.turn("download", shop.asker(&headers, from), 300)?;
    let who = visitor(&shop, &headers).await?;
    let entry = shop.seen(id, who.as_ref()).await?;
    Ok(api::package(&shop, entry).await?)
}

async fn map(State(shop): State<Shared>, Path(id): Path<i64>, headers: HeaderMap) -> Seen {
    let who = visitor(&shop, &headers).await?;
    let entry = shop.seen(id, who.as_ref()).await?;
    Ok(api::picture(&shop, &entry).await?)
}

async fn report(
    State(shop): State<Shared>,
    Path(id): Path<i64>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Form(report): Form<Report>,
) -> Seen {
    shop.turn("report", shop.asker(&headers, from), 10)?;
    shop.seen(id, None).await?;
    api::take_report(&shop, id, &report).await?;
    let who = visitor(&shop, &headers).await?;
    let body = html! {
        h1 { "Thank you" }
        p { "A moderator will look at it. " a href="/" { "See other adventures" } "." }
    };
    Ok(page("Reported", who.as_ref(), body).into_response())
}

async fn stars(
    State(shop): State<Shared>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Form(given): Form<Stars>,
) -> Seen {
    let who = member(&shop, &headers).await?;
    api::rate(&shop, id, &who, given.stars).await?;
    Ok(Redirect::to(&format!("/a/{id}")).into_response())
}

async fn remove(State(shop): State<Shared>, Path(id): Path<i64>, headers: HeaderMap) -> Seen {
    let who = member(&shop, &headers).await?;
    api::remove_own(&shop, id, &who).await?;
    Ok(Redirect::to("/me").into_response())
}

// ---- Signing in ----

/// The hash of an app's secret, if an app sent the person here.
#[derive(Default, Deserialize)]
#[serde(default)]
struct App {
    app: String,
}

/// Where somebody goes once it is known who they are.
fn onward(who: &Account, app: &str) -> String {
    match (&who.name, unhex(app).is_some()) {
        (None, _) => format!("/name?app={}", escape(app)),
        (_, true) => format!("/let-in?app={app}"),
        (_, false) => "/me".into(),
    }
}

async fn sign_in(
    State(shop): State<Shared>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    Query(App { app }): Query<App>,
    headers: HeaderMap,
) -> Seen {
    if let Some(who) = visitor(&shop, &headers).await? {
        return Ok(Redirect::to(&onward(&who, &app)).into_response());
    }
    shop.turn("sign in", shop.asker(&headers, from), 60)?;
    let Login::Tanuki(tanuki) = &shop.config.login else {
        let body = html! {
            h1 { "Who are you?" }
            p { "This workshop is only being tried out, so it believes whatever you say." }
            form.row method="post" action="/try-out" {
                input name="who" aria-label="Who you are" required;
                input type="hidden" name="app" value=(app);
                button { "Sign in" }
            }
        };
        return Ok(page("Sign in", None, body).into_response());
    };
    let (state, verifier) = (secret(), secret());
    shop.store
        .arrive(&sha(state.as_bytes()), &verifier, unhex(&app))
        .await?;
    let cookie = set_cookie(&shop, ARRIVAL, &state, 1_800);
    Ok(([cookie], Redirect::to(&tanuki.address(&state, &verifier))).into_response())
}

async fn begin(shop: &Shop, subject: &str, app: &str) -> Seen {
    let who = shop.store.account_of(subject).await?;
    if who.banned {
        let words = "The moderators have closed this account.";
        return Err(Refused(StatusCode::FORBIDDEN, words.into()).into());
    }
    let token = secret();
    shop.store.session(&sha(token.as_bytes()), who.id).await?;
    let cookie = set_cookie(shop, SESSION, &token, 90 * 24 * 3_600);
    Ok(([cookie], Redirect::to(&onward(&who, app))).into_response())
}

#[derive(Deserialize)]
struct Try {
    who: String,
    app: String,
}

async fn try_out(State(shop): State<Shared>, Form(Try { who, app }): Form<Try>) -> Seen {
    match (&shop.config.login, who.trim()) {
        (Login::Tanuki(_), _) => Err(Refused::nothing().into()),
        (Login::TryOut, "") => Err(Refused::because("Say who you are.").into()),
        (Login::TryOut, who) => begin(&shop, who, &app).await,
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Back {
    code: String,
    state: String,
}

async fn come_back(
    State(shop): State<Shared>,
    headers: HeaderMap,
    Query(back): Query<Back>,
) -> Seen {
    let Login::Tanuki(tanuki) = &shop.config.login else {
        return Err(Refused::nothing().into());
    };
    let again = || Refused::because("Signing in did not work out. Please begin again.");
    // Else somebody could sign another person in as themselves.
    if cookie(&headers, ARRIVAL).as_ref() != Some(&back.state) || back.code.is_empty() {
        return Err(again().into());
    }
    let arrived = shop.store.arrived(&sha(back.state.as_bytes())).await?;
    let (verifier, app) = arrived.ok_or_else(again)?;
    let tanuki = tanuki.clone();
    let subject = tokio::task::spawn_blocking(move || tanuki.who(&back.code, &verifier)).await;
    let subject = subject.map_err(|e| Refused::inside(e.to_string()))??;
    begin(
        &shop,
        &subject,
        &app.map(|a| crate::hex(&a)).unwrap_or_default(),
    )
    .await
}

const LONGEST_NAME: usize = 24;

/// Plain letters only, so that no name can look just like another.
fn is_name(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || " -_".contains(c);
    (3..=LONGEST_NAME).contains(&name.len())
        && name.chars().all(plain)
        && name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !name.contains("  ")
}

async fn ask_name(
    State(shop): State<Shared>,
    headers: HeaderMap,
    Query(App { app }): Query<App>,
) -> Seen {
    let who = visitor(&shop, &headers).await?;
    let who = who.ok_or_else(Refused::stranger)?;
    if who.name.is_some() {
        return Ok(Redirect::to(&onward(&who, &app)).into_response());
    }
    let body = html! {
        h1 { "Choose a name" }
        p { "Your adventures and nothing else will carry it. It cannot be changed later, because players tell adventures apart by who made them." }
        form.row method="post" action="/name" {
            input name="name" aria-label="Name" required minlength="3" maxlength=(LONGEST_NAME) autocomplete="off";
            input type="hidden" name="app" value=(app);
            button { "Take this name" }
        }
        p.quiet { "3 to " (LONGEST_NAME) " letters from A to Z, digits, spaces, - or _. By going on you agree to the " a href="/rules" { "rules" } "." }
    };
    Ok(page("Choose a name", None, body).into_response())
}

#[derive(Deserialize)]
struct Name {
    name: String,
    app: String,
}

async fn name(State(shop): State<Shared>, headers: HeaderMap, Form(asked): Form<Name>) -> Seen {
    let who = visitor(&shop, &headers).await?;
    let mut who = who.ok_or_else(Refused::stranger)?;
    let name = asked.name.trim();
    if !is_name(name) {
        return Err(
            Refused::because("That cannot be a name here. Go back and choose another.").into(),
        );
    }
    shop.store.call(who.id, name).await?;
    who.name = Some(name.into());
    Ok(Redirect::to(&onward(&who, &asked.app)).into_response())
}

async fn ask_let_in(
    State(shop): State<Shared>,
    headers: HeaderMap,
    Query(App { app }): Query<App>,
) -> Seen {
    let who = member(&shop, &headers).await?;
    unhex(&app).ok_or_else(Refused::nothing)?;
    let body = html! {
        h1 { "Does your Studio show this?" }
        p.code { (code(&app)) }
        p { "If it does, let it in. It can then publish adventures as " strong { (who.name.as_deref().unwrap_or_default()) } "." }
        p.bad { "If you did not just press “Sign in” in the Studio, somebody else may be trying to use your account. Close this page." }
        form.row method="post" action="/let-in" {
            input type="hidden" name="app" value=(app);
            button { "It does, let it in" }
            a.button.plain href="/" { "No" }
        }
    };
    Ok(page("Let the Studio in", Some(&who), body).into_response())
}

async fn let_in(
    State(shop): State<Shared>,
    headers: HeaderMap,
    Form(App { app }): Form<App>,
) -> Seen {
    let who = member(&shop, &headers).await?;
    let app = unhex(&app).ok_or_else(Refused::nothing)?;
    shop.store.let_app_in(&app, who.id).await?;
    let body = html! {
        h1 { "Done" }
        p { "The Studio is signed in. You can close this page." }
    };
    Ok(page("Done", Some(&who), body).into_response())
}

async fn me(State(shop): State<Shared>, headers: HeaderMap) -> Seen {
    let who = member(&shop, &headers).await?;
    let mine = shop.store.of(who.id).await?;
    let body = html! {
        h1 { (who.name.as_deref().unwrap_or_default()) }
        @if shop.is_moderator(&who) { p { a href="/moderation" { "Moderation" } } }
        h2 { "What you published" }
        @if mine.is_empty() { p { "Nothing yet. Publish from the Studio, with “Workshop” at the top." } }
        @for entry in &mine {
            @let l = &entry.mine.listing;
            div.item {
                a href=(format!("/a/{}", l.id)) { (l.name) }
                span.quiet { ", version " (l.version) ", " (stars_of(l)) ", downloaded " (l.downloads) " times" }
                (standing(entry.mine.state, &entry.mine.why))
            }
        }
        h2 { "Your account" }
        form method="post" action="/sign-out" { button.plain { "Sign out" } }
        details {
            summary { "Leave the workshop" }
            form method="post" action="/leave" {
                p { "This removes your account here, your ratings, and everything you published, for good. Your account at Optimistic Tanuki stays." }
                button { "Remove all of it" }
            }
        }
    };
    Ok(page("You", Some(&who), body).into_response())
}

fn out(shop: &Shop) -> Response {
    ([set_cookie(shop, SESSION, "", 0)], Redirect::to("/")).into_response()
}

async fn sign_out(State(shop): State<Shared>, headers: HeaderMap) -> Seen {
    if let Some(token) = cookie(&headers, SESSION) {
        shop.store.sign_out(&sha(token.as_bytes())).await?;
    }
    Ok(out(&shop))
}

async fn leave(State(shop): State<Shared>, headers: HeaderMap) -> Seen {
    let who = visitor(&shop, &headers).await?;
    shop.store
        .leave(&who.ok_or_else(Refused::stranger)?)
        .await?;
    Ok(out(&shop))
}

async fn rules(State(shop): State<Shared>, headers: HeaderMap) -> Seen {
    let who = visitor(&shop, &headers).await?;
    let body = html! {
        h1 { "Rules" }
        p { "Publish what you made, or may pass on. Do not publish anything hateful, bullying, sexual or cruel, or anybody's private details. Moderators take such things down, and close the accounts of people who go on with it." }
        p { "Anybody can report an adventure, without signing in, on its page or in the game. Players can also hide everything by one creator in the game." }
        @match shop.config.review {
            Review::Nothing => p { "What you publish is seen at once, unless a moderator had to take something of yours down." },
            Review::Newcomers => p { "A moderator looks at what you publish first, until something of yours has been let through. From then on it is seen at once, for as long as nothing has to be taken down." },
            Review::Everything => p { "A moderator looks at everything before others see it." },
        }
        h2 { "Your work" }
        p { "It stays yours. You choose its licence, and by publishing you allow this workshop to pass it on for as long as it is here. You can remove it at any time; players who have it keep it." }
        h2 { "What is kept about you" }
        p { "The name you choose, what you publish, what you rate, and an identifier from the login service. Not your e-mail address, which this workshop never learns. Reports are kept without who made them. If you leave, all of it is removed; if the moderators closed your account, only the identifier stays." }
        @if !shop.config.contact.is_empty() {
            h2 { "Who runs this" }
            p { (shop.config.contact) }
        }
    };
    Ok(page("Rules", who.as_ref(), body).into_response())
}

// ---- Moderation ----

async fn moderator(shop: &Shop, headers: &HeaderMap) -> Result<Account, Refused> {
    let who = member(shop, headers).await?;
    match shop.is_moderator(&who) {
        true => Ok(who),
        false => Err(Refused::nothing()),
    }
}

/// One form for everything that can be decided about an adventure.
fn verdict(id: i64, choices: &[(&str, &str)]) -> Html {
    html! {
        form.row method="post" action="/moderation" {
            input type="hidden" name="id" value=(id);
            input name="why" maxlength="300" aria-label="Why" placeholder="Why (its author reads this)";
            @for (what, words) in choices {
                button.plain name="what" value=(what) { (words) }
            }
        }
    }
}

async fn moderation(State(shop): State<Shared>, headers: HeaderMap) -> Seen {
    let who = moderator(&shop, &headers).await?;
    let waiting = shop.store.waiting().await?;
    let reports = shop.store.reports().await?;
    let decisions = shop.store.decisions().await?;
    let body = html! {
        h1 { "Moderation" }
        h2 { "Waiting to be seen" }
        @if waiting.is_empty() { p { "Nothing." } }
        @for entry in &waiting {
            @let l = &entry.mine.listing;
            div.item {
                a href=(format!("/a/{}", l.id)) { (l.name) } " by " (l.author) ", version " (l.version)
                p.about { (l.about) }
                (verdict(l.id, &[("show", "Let it through"), ("down", "Take it down")]))
            }
        }
        h2 { "Reports" }
        @if reports.is_empty() { p { "None." } }
        @for r in &reports {
            div.item {
                a href=(format!("/a/{}", r.adventure)) { (r.name) } " by " (r.author) ", "
                (days_ago(r.made)) ": " strong { (r.why) }
                p.about { (r.words) }
                (verdict(r.adventure, &[("fine", "It is fine"), ("down", "Take it down")]))
            }
        }
        h2 { "Somebody or something else" }
        form.row method="post" action="/moderation" {
            input name="name" aria-label="Creator" placeholder="Name of a creator";
            input name="why" maxlength="300" aria-label="Why" placeholder="Why";
            button.plain name="what" value="ban" { "Close their account" }
            button.plain name="what" value="unban" { "Open it again" }
        }
        form.row method="post" action="/moderation" {
            input name="id" inputmode="numeric" aria-label="Number" placeholder="Number of an adventure";
            input name="why" maxlength="300" aria-label="Why" placeholder="Why";
            button.plain name="what" value="show" { "Show it" }
            button.plain name="what" value="down" { "Take it down" }
        }
        p.quiet { "The number of an adventure is at the end of its address." }
        h2 { "What was decided" }
        @for d in &decisions {
            div.item.quiet { (days_ago(d.made)) ", " (d.moderator) ": " (d.what) " " (d.about) @if !d.why.is_empty() { ": " (d.why) } }
        }
    };
    Ok(page("Moderation", Some(&who), body).into_response())
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Verdict {
    what: String,
    id: String,
    name: String,
    why: String,
}

async fn judge(State(shop): State<Shared>, headers: HeaderMap, Form(v): Form<Verdict>) -> Seen {
    let who = moderator(&shop, &headers).await?;
    let store = &shop.store;
    let why: String = v.why.trim().chars().take(300).collect();
    let reasoned = || match why.is_empty() {
        true => Err(Refused::because("Say why. Whoever made it should know.")),
        false => Ok(()),
    };
    let (what, about) = match v.what.as_str() {
        what @ ("ban" | "unban") => {
            let ban = what == "ban";
            if ban {
                reasoned()?;
            }
            let them = store.named(v.name.trim()).await?;
            let them = them.ok_or_else(|| Refused::because("Nobody has that name."))?;
            if shop.config.moderators.contains(&them.subject) {
                return Err(Refused::because("They are a moderator.").into());
            }
            store.ban(them.id, ban).await?;
            let what = if ban {
                "closed the account of"
            } else {
                "opened the account of"
            };
            (what, them.name.unwrap_or_default())
        }
        what @ ("show" | "down" | "fine") => {
            let id = v.id.trim().parse().map_err(|_| Refused::nothing())?;
            let (entry, _) = store.one(id).await?.ok_or_else(Refused::nothing)?;
            let what = match what {
                "show" => {
                    store.judge(id, Shown::Shown, "").await?;
                    "let through"
                }
                "down" => {
                    reasoned()?;
                    store.judge(id, Shown::Down, &why).await?;
                    store.close_reports(id).await?;
                    "took down"
                }
                _ => {
                    store.close_reports(id).await?;
                    "found nothing wrong with"
                }
            };
            let l = entry.mine.listing;
            (what, format!("{} by {}", l.name, l.author))
        }
        _ => return Err(Refused::because("Choose what to do.").into()),
    };
    store
        .decide(who.name.as_deref().unwrap_or_default(), what, &about, &why)
        .await?;
    Ok(Redirect::to("/moderation").into_response())
}
