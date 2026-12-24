//! The whole service, with a real Postgres, as a browser and the Studio use it.
//!
//! `WORKSHOP_TEST_DATABASE` says where Postgres is, without a database, such as
//! `postgres://postgres:postgres@127.0.0.1:5432`. Each test makes one of its own.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as BASE64;
use content::Adventure;
use ed25519_dalek::{Signer, SigningKey};
use package::Package;
use package::listing::{Listing, Me, Mine, Page, Session, State as Shown, code};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use workshop::{Config, Login, Review, Tanuki};

struct Service {
    address: String,
    files: PathBuf,
    /// The service stops with it.
    _runtime: Runtime,
}

struct Answer {
    status: u16,
    headers: ureq::http::HeaderMap,
    body: Vec<u8>,
}

impl Answer {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    fn json<T: DeserializeOwned>(&self) -> T {
        let read = serde_json::from_slice(&self.body);
        read.unwrap_or_else(|e| panic!("{e}: {} {}", self.status, self.text()))
    }

    fn to(&self) -> &str {
        self.headers["location"].to_str().unwrap()
    }
}

/// Somebody with a browser, and maybe a Studio.
#[derive(Default)]
struct Person {
    cookies: Vec<(String, String)>,
    token: Option<String>,
}

impl Service {
    fn open(name: &str, review: Review, login: impl FnOnce(&str) -> Login) -> Self {
        let server = std::env::var("WORKSHOP_TEST_DATABASE")
            .expect("WORKSHOP_TEST_DATABASE says where Postgres is, see the top of this file");
        let files = std::env::temp_dir().join(format!("workshop-{name}-{}", std::process::id()));
        let runtime = Runtime::new().unwrap();
        let door = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let address = format!("http://{}", door.local_addr().unwrap());
        let config = Config {
            database: format!("{server}/workshop_{name}"),
            files: files.clone(),
            login: login(&address),
            address: address.clone(),
            moderators: vec!["mod".into()],
            review,
            proxied: false,
            contact: "contact@shop.test".into(),
        };
        runtime.block_on(async {
            use sqlx::Connection;
            let maker = sqlx::PgConnection::connect(&format!("{server}/postgres")).await;
            let mut maker = maker.expect("Postgres is there");
            for ask in ["drop database if exists", "create database"] {
                let ask = sqlx::AssertSqlSafe(format!("{ask} workshop_{name}"));
                sqlx::query(ask).execute(&mut maker).await.unwrap();
            }
        });
        let shop = runtime.block_on(workshop::shop(config)).unwrap();
        let shop = shop.into_make_service_with_connect_info::<SocketAddr>();
        runtime.spawn(async move { axum::serve(door, shop).await });
        Self {
            address,
            files,
            _runtime: runtime,
        }
    }

    fn try_out(name: &str, review: Review) -> Self {
        Self::open(name, review, |_| Login::TryOut)
    }

    /// Signs in on the pages and with the Studio, and takes the name.
    fn person(&self, subject: &str, name: &str) -> Person {
        let mut who = Person::default();
        who.form(self, "/try-out", &[("who", subject), ("app", "")]);
        who.form(self, "/name", &[("name", name), ("app", "")]);
        let secret = format!("the secret of {subject}");
        let hash = hex(&secret);
        assert_eq!(who.claim(self, &secret).status, 202);
        let asked = who.get(self, &format!("/sign-in?app={hash}"));
        assert_eq!(asked.to(), format!("/let-in?app={hash}"));
        let asked = who.get(self, asked.to());
        assert!(asked.text().contains(&code(&hash)));
        assert_eq!(
            who.claim(self, &secret).status,
            202,
            "not before they agree"
        );
        assert_eq!(who.form(self, "/let-in", &[("app", &hash)]).status, 200);
        who.token = Some(who.claim(self, &secret).json::<Session>().token);
        assert_eq!(who.claim(self, &secret).status, 202, "only once");
        who
    }

    fn listed(&self) -> Vec<Listing> {
        let page = Person::default().api(self, "GET", "/adventures", &[]);
        page.json::<Page>().listings
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.files);
    }
}

fn hex(secret: &str) -> String {
    let hash = Sha256::digest(secret);
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

impl Person {
    fn ask(&mut self, method: &str, address: &str, more: &[(&str, &str)], body: &[u8]) -> Answer {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .build()
            .new_agent();
        let mut ask = ureq::http::Request::builder().method(method).uri(address);
        for (name, value) in more {
            ask = ask.header(*name, *value);
        }
        let ask = ask.body(body.to_vec()).unwrap();
        let mut answer = agent.run(ask).unwrap();
        for set in answer.headers().get_all("set-cookie") {
            let set = set.to_str().unwrap();
            assert!(set.contains("HttpOnly") && set.contains("SameSite=Lax"));
            let (name, value) = set.split(';').next().unwrap().split_once('=').unwrap();
            self.cookies.retain(|(n, _)| n != name);
            if !value.is_empty() {
                self.cookies.push((name.into(), value.into()));
            }
        }
        Answer {
            status: answer.status().as_u16(),
            headers: answer.headers().clone(),
            body: answer.body_mut().read_to_vec().unwrap(),
        }
    }

    fn cookie(&self) -> String {
        let all = self.cookies.iter().map(|(n, v)| format!("{n}={v}"));
        all.collect::<Vec<_>>().join("; ")
    }

    fn get(&mut self, shop: &Service, path: &str) -> Answer {
        let cookie = self.cookie();
        let address = format!("{}{path}", shop.address);
        self.ask("GET", &address, &[("cookie", &cookie)], &[])
    }

    fn form_from(
        &mut self,
        shop: &Service,
        origin: &str,
        path: &str,
        parts: &[(&str, &str)],
    ) -> Answer {
        let odd = |v: &str| v.replace('%', "%25").replace('&', "%26").replace(' ', "+");
        let parts = parts.iter().map(|(n, v)| format!("{n}={}", odd(v)));
        let body = parts.collect::<Vec<_>>().join("&");
        let cookie = self.cookie();
        let more = [
            ("cookie", cookie.as_str()),
            ("origin", origin),
            ("content-type", "application/x-www-form-urlencoded"),
        ];
        let address = format!("{}{path}", shop.address);
        self.ask("POST", &address, &more, body.as_bytes())
    }

    fn form(&mut self, shop: &Service, path: &str, parts: &[(&str, &str)]) -> Answer {
        self.form_from(shop, &shop.address.clone(), path, parts)
    }

    fn api(&mut self, shop: &Service, method: &str, path: &str, body: &[u8]) -> Answer {
        let token = format!("Bearer {}", self.token.clone().unwrap_or_default());
        let mut more = vec![("content-type", "application/json")];
        if self.token.is_some() {
            more.push(("authorization", &token));
        }
        let address = format!("{}/api{path}", shop.address);
        self.ask(method, &address, &more, body)
    }

    fn claim(&mut self, shop: &Service, secret: &str) -> Answer {
        let body = json!({ "secret": secret }).to_string();
        self.api(shop, "POST", "/session", body.as_bytes())
    }

    fn publish(&mut self, shop: &Service, of: Option<i64>, bytes: &[u8]) -> Answer {
        let of = of.map(|id| format!("?of={id}")).unwrap_or_default();
        self.api(shop, "POST", &format!("/adventures{of}"), bytes)
    }

    fn published(&mut self, shop: &Service, of: Option<i64>, bytes: &[u8]) -> Mine {
        let answer = self.publish(shop, of, bytes);
        assert_eq!(answer.status, 200, "{}", answer.text());
        answer.json()
    }

    fn judge(&mut self, shop: &Service, what: &str, id: i64, why: &str) -> Answer {
        let id = id.to_string();
        self.form(
            shop,
            "/moderation",
            &[("what", what), ("id", &id), ("why", why)],
        )
    }
}

fn package(change: impl FnOnce(&mut Adventure)) -> Vec<u8> {
    let text = include_str!("../../../adventures/first-city.json");
    let mut adventure: Adventure = serde_json::from_str(text).unwrap();
    adventure.licence = "CC BY 4.0".into();
    change(&mut adventure);
    let read = |folder: &str, name: &str| {
        let all = concat!(env!("CARGO_MANIFEST_DIR"), "/../../adventures");
        std::fs::read(format!("{all}/{folder}/{name}"))
            .unwrap()
            .into()
    };
    let voices = adventure.voices().map(|v| (&v.file, "voices"));
    let sounds = adventure.sounds.iter().map(|s| (&s.file, "sounds"));
    let files = voices.chain(sounds);
    let files = files.map(|(file, folder)| (file.clone(), read(folder, file)));
    let files = files.collect();
    Package::new(adventure, &files).write().unwrap()
}

#[test]
fn what_is_published_can_be_found_fetched_and_rated() {
    let shop = Service::try_out("found", Review::Nothing);
    let (mut ann, mut ben) = (shop.person("a", "Ann"), shop.person("b", "Ben"));
    let mine = ann.published(&shop, None, &package(|a| a.author = "Somebody Else".into()));
    assert_eq!((mine.state, mine.listing.version), (Shown::Shown, 1));
    let id = mine.listing.id;

    let listed = shop.listed();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].author.as_str(), listed[0].rating()),
        ("Ann", None)
    );

    // Without signing in at all.
    let mut anyone = Person::default();
    let file = anyone.api(&shop, "GET", &format!("/adventures/{id}/file"), &[]);
    let read = Package::read(&file.body).unwrap().adventure;
    assert_eq!(
        (read.author.as_str(), read.version),
        ("Ann", 1),
        "who sent it, not who it says"
    );
    let map = anyone.api(&shop, "GET", &format!("/adventures/{id}/map.png"), &[]);
    assert!(map.body.starts_with(b"\x89PNG"));

    // A newer version takes the place of the older one, and only its author's.
    let newer = package(|a| a.name = "Second & <b>Best</b>".into());
    assert_eq!(ben.publish(&shop, Some(id), &newer).status, 404);
    let again = ann.published(&shop, Some(id), &newer);
    assert_eq!((again.listing.id, again.listing.version), (id, 2));
    assert_eq!(shop.listed().len(), 1);

    let stars = |n: i32| json!({ "stars": n }).to_string();
    let path = format!("/adventures/{id}/stars");
    assert_eq!(
        ann.api(&shop, "PUT", &path, stars(5).as_bytes()).status,
        422,
        "her own"
    );
    assert_eq!(
        ben.api(&shop, "PUT", &path, stars(6).as_bytes()).status,
        422
    );
    assert_eq!(
        anyone.api(&shop, "PUT", &path, stars(5).as_bytes()).status,
        401
    );
    for n in [1, 4] {
        assert_eq!(
            ben.api(&shop, "PUT", &path, stars(n).as_bytes()).status,
            204
        );
    }
    let listed = shop.listed();
    assert_eq!(
        (listed[0].ratings, listed[0].rating()),
        (1, Some(40)),
        "he changed his mind"
    );
    assert_eq!(listed[0].downloads, 1);

    let page = anyone.get(&shop, &format!("/a/{id}"));
    assert!(page.text().contains("Second &amp; &lt;b&gt;Best&lt;/b&gt;"));
    assert!(
        page.headers["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("default-src 'none'")
    );
    let found = |anyone: &mut Person, what: &str| {
        let page = anyone.api(&shop, "GET", &format!("/adventures?{what}"), &[]);
        page.json::<Page>().listings.len()
    };
    assert_eq!(found(&mut anyone, "search=second"), 1);
    assert_eq!(found(&mut anyone, "search=%25"), 0, "not a pattern");
    assert_eq!(found(&mut anyone, "by=Ann&best=true"), 1);
    assert_eq!(found(&mut anyone, "by=Ben"), 0);
    assert_eq!(found(&mut anyone, "page=1"), 0);
    assert_eq!(found(&mut anyone, "page=-1"), 1);

    assert_eq!(
        ben.api(&shop, "DELETE", &format!("/adventures/{id}"), &[])
            .status,
        404
    );
    assert_eq!(
        ann.api(&shop, "DELETE", &format!("/adventures/{id}"), &[])
            .status,
        204
    );
    assert!(shop.listed().is_empty());
    let left = std::fs::read_dir(&shop.files).unwrap().count();
    assert_eq!(left, 0, "its files are gone too");
}

#[test]
fn what_cannot_be_played_is_refused() {
    let shop = Service::try_out("refused", Review::Nothing);
    let mut ann = shop.person("a", "Ann");
    let refused = |ann: &mut Person, bytes: &[u8]| {
        let answer = ann.publish(&shop, None, bytes);
        assert_eq!(answer.status, 422, "{}", answer.text());
        answer.json::<Value>()["problem"]
            .as_str()
            .unwrap()
            .to_string()
    };
    refused(&mut ann, b"not a zip");
    assert!(refused(&mut ann, &package(|a| a.licence.clear())).contains("licence"));
    assert!(refused(&mut ann, &package(|a| a.buildings.clear())).contains("cannot be played"));
    refused(&mut ann, &vec![0; package::LARGEST + 1]);
    let whole = package(|_| {});
    assert_eq!(Person::default().publish(&shop, None, &whole).status, 401);
    assert!(shop.listed().is_empty());
}

#[test]
fn moderators_let_newcomers_through_and_take_things_down() {
    let shop = Service::try_out("moderated", Review::Newcomers);
    let (mut ann, mut mo) = (shop.person("a", "Ann"), shop.person("mod", "Moira"));
    let mut anyone = Person::default();
    let first = ann.published(&shop, None, &package(|_| {}));
    let id = first.listing.id;
    assert_eq!(first.state, Shown::Waiting);
    assert!(shop.listed().is_empty());
    for path in ["", "/file", "/map.png"] {
        let page = format!("/a/{id}{path}");
        assert_eq!(anyone.get(&shop, &page).status, 404);
        assert_eq!(ann.get(&shop, &page).status, 200);
        assert_eq!(mo.get(&shop, &page).status, 200);
    }

    assert_eq!(anyone.get(&shop, "/moderation").status, 401);
    assert_eq!(ann.get(&shop, "/moderation").status, 404);
    assert_eq!(ann.judge(&shop, "show", id, "").status, 404);
    assert!(mo.get(&shop, "/moderation").text().contains("by Ann"));
    assert_eq!(mo.judge(&shop, "show", id, "").status, 303);
    assert_eq!(shop.listed().len(), 1);

    // She is no newcomer now.
    let second = ann.published(&shop, None, &package(|a| a.name = "Another".into()));
    assert_eq!(second.state, Shown::Shown);

    let report = json!({ "why": "Hateful or bullying", "words": "Look at the texts" }).to_string();
    let path = format!("/adventures/{id}/reports");
    assert_eq!(
        anyone.api(&shop, "POST", &path, report.as_bytes()).status,
        204
    );
    let odd = json!({ "why": "I am bored", "words": "" }).to_string();
    assert_eq!(anyone.api(&shop, "POST", &path, odd.as_bytes()).status, 422);
    assert!(
        mo.get(&shop, "/moderation")
            .text()
            .contains("Look at the texts")
    );
    assert_eq!(
        mo.judge(&shop, "down", id, "").status,
        422,
        "she should know why"
    );
    assert_eq!(mo.judge(&shop, "down", id, "Insults a village").status, 303);
    assert!(
        !mo.get(&shop, "/moderation")
            .text()
            .contains("Look at the texts")
    );
    assert_eq!(shop.listed().len(), 1);
    let me: Me = ann.api(&shop, "GET", "/me", &[]).json();
    let down = me.mine.iter().find(|m| m.listing.id == id).unwrap();
    assert_eq!(
        (down.state, down.why.as_str()),
        (Shown::Down, "Insults a village")
    );

    // Neither a new version nor publishing it again as new gets around that.
    let again = ann.published(&shop, Some(id), &package(|_| {}));
    assert_eq!(again.state, Shown::Waiting);
    let gone = ann.api(&shop, "DELETE", &format!("/adventures/{id}"), &[]);
    assert_eq!(gone.status, 204);
    let anew = ann.published(&shop, None, &package(|_| {}));
    assert_eq!(anew.state, Shown::Waiting);

    let ban = [("what", "ban"), ("name", "ann"), ("why", "Goes on with it")];
    assert_eq!(mo.form(&shop, "/moderation", &ban).status, 303);
    assert!(shop.listed().is_empty(), "nothing of hers is seen");
    assert_eq!(ann.publish(&shop, None, &package(|_| {})).status, 401);
    assert_eq!(ann.get(&shop, "/me").status, 401);
    let back = ann.form(&shop, "/try-out", &[("who", "a"), ("app", "")]);
    assert_eq!(back.status, 403);
    let unban = [("what", "unban"), ("name", "Ann"), ("why", "")];
    assert_eq!(mo.form(&shop, "/moderation", &unban).status, 303);
    assert_eq!(shop.listed().len(), 1);
    let itself = [("what", "ban"), ("name", "Moira"), ("why", "Oops")];
    assert_eq!(mo.form(&shop, "/moderation", &itself).status, 422);
    let log = mo.get(&shop, "/moderation").text();
    assert!(log.contains("closed the account of Ann") && log.contains("took down"));
}

#[test]
fn names_are_plain_and_belong_to_one_person() {
    let shop = Service::try_out("names", Review::Nothing);
    let _ann = shop.person("a", "Ann");
    let mut ben = Person::default();
    let go = ben.form(&shop, "/try-out", &[("who", "b"), ("app", "")]);
    assert_eq!(go.to(), "/name?app=");
    let mut call = |name: &str| {
        ben.form(&shop, "/name", &[("name", name), ("app", "")])
            .status
    };
    for bad in [
        "",
        "Al",
        "ann",
        "ANN",
        "Аnn",
        "a  b",
        "-Ben",
        "<script>",
        &"n".repeat(25),
    ] {
        assert_eq!(call(bad), 422, "{bad}");
    }
    assert_eq!(call("Ben of Kos"), 303);
    assert_eq!(call("Another"), 422, "once and for all");
}

#[test]
fn other_sites_cannot_act_for_somebody() {
    let shop = Service::try_out("sites", Review::Nothing);
    let mut ann = shop.person("a", "Ann");
    ann.published(&shop, None, &package(|_| {}));
    for origin in ["https://evil.test", "null", ""] {
        let left = ann.form_from(&shop, origin, "/leave", &[]);
        assert_eq!(left.status, 403);
    }
    // Nor does the cookie count where every site may ask.
    let cookie = ann.cookie();
    let address = format!("{}/api/me", shop.address);
    assert_eq!(
        ann.ask("GET", &address, &[("cookie", &cookie)], &[]).status,
        401
    );

    assert_eq!(ann.form(&shop, "/leave", &[]).status, 303);
    assert!(shop.listed().is_empty(), "everything goes with her");
    assert_eq!(ann.api(&shop, "GET", "/me", &[]).status, 401);
}

#[derive(Default)]
struct Seen {
    asked: Vec<Value>,
    revoked: Vec<Value>,
}

/// Stands in for Optimistic Tanuki. The code is the name of who signs in.
fn login_service(runtime: &Runtime) -> (String, Arc<Mutex<Seen>>) {
    let door = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
    let issuer = format!("http://{}", door.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Seen::default()));
    let key = SigningKey::from_bytes(&[7; 32]);
    let public = BASE64.encode(key.verifying_key().as_bytes());
    let token = {
        let issuer = issuer.clone();
        async move |State(seen): State<Arc<Mutex<Seen>>>, Json(ask): Json<Value>| {
            let head = json!({ "alg": "EdDSA", "kid": "k" }).to_string();
            let claims = json!({ "iss": issuer, "aud": ask["client_id"], "sub": ask["code"], "exp": 4_000_000_000_i64 });
            let signed = format!(
                "{}.{}",
                BASE64.encode(head),
                BASE64.encode(claims.to_string())
            );
            let signature = BASE64.encode(key.sign(signed.as_bytes()).to_bytes());
            seen.lock().unwrap().asked.push(ask);
            Json(json!({ "access_token": format!("{signed}.{signature}"), "refresh_token": "r" }))
        }
    };
    let keys = json!({ "keys": [{ "kty": "OKP", "crv": "Ed25519", "kid": "k", "x": public }] });
    let revoke = async |State(seen): State<Arc<Mutex<Seen>>>, Json(ask): Json<Value>| {
        seen.lock().unwrap().revoked.push(ask);
    };
    let service = Router::new()
        .route("/api/oauth/token", post(token))
        .route("/api/oauth/jwks.json", get(async move || Json(keys)))
        .route("/api/oauth/revoke", post(revoke))
        .with_state(seen.clone());
    runtime.spawn(async move { axum::serve(door, service).await });
    (issuer, seen)
}

fn part<'a>(address: &'a str, name: &str) -> &'a str {
    let parts = address.split_once('?').unwrap().1.split('&');
    let mut parts = parts.filter_map(|p| p.split_once('='));
    parts.find(|(n, _)| *n == name).unwrap().1
}

#[test]
fn the_login_service_says_who_somebody_is() {
    let runtime = Runtime::new().unwrap();
    let (issuer, seen) = login_service(&runtime);
    let tanuki = |address: &str| {
        Login::Tanuki(Tanuki {
            issuer: issuer.clone(),
            client: "jank-city".into(),
            back: format!("{address}/api/auth/ot/callback"),
        })
    };
    let shop = Service::open("login", Review::Nothing, tanuki);
    let hash = hex("a secret of the Studio");
    let mut ann = Person::default();
    assert_eq!(
        ann.form(&shop, "/try-out", &[("who", "a"), ("app", "")])
            .status,
        404
    );

    let gone = ann.get(&shop, &format!("/sign-in?app={hash}"));
    let to = gone.to().to_string();
    assert!(to.starts_with(&format!("{issuer}/api/oauth/authorize?")));
    let state = part(&to, "state");
    let back = format!("/api/auth/ot/callback?code=ann&state={state}");

    // Whoever follows somebody else's way back does not become them.
    assert_eq!(Person::default().get(&shop, &back).status, 422);
    let come = ann.get(&shop, &back);
    assert_eq!(come.to(), format!("/name?app={hash}"));
    assert_eq!(ann.get(&shop, &back).status, 422, "only once");
    let named = ann.form(&shop, "/name", &[("name", "Ann"), ("app", &hash)]);
    assert_eq!(named.to(), format!("/let-in?app={hash}"));

    let seen = seen.lock().unwrap();
    let verifier = seen.asked[0]["code_verifier"].as_str().unwrap();
    assert_eq!(
        BASE64.encode(Sha256::digest(verifier)),
        part(&to, "code_challenge")
    );
    assert_eq!(seen.revoked[0]["token"], "r");
}

#[test]
fn everything_but_signing_in_works_without_the_login_service() {
    let gone = |address: &str| {
        Login::Tanuki(Tanuki {
            issuer: "http://127.0.0.1:9".into(),
            client: "jank-city".into(),
            back: format!("{address}/api/auth/ot/callback"),
        })
    };
    let shop = Service::open("alone", Review::Nothing, gone);
    let mut ann = Person::default();
    let to = ann.get(&shop, "/sign-in").to().to_string();
    let back = format!(
        "/api/auth/ot/callback?code=ann&state={}",
        part(&to, "state")
    );
    let answer = ann.get(&shop, &back);
    assert_eq!(answer.status, 502);
    assert!(answer.text().contains("Everything else still works"));
    for path in ["/", "/rules", "/style.css"] {
        assert_eq!(ann.get(&shop, path).status, 200);
    }
}
