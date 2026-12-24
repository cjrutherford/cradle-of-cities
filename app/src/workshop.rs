//! Talks to a workshop: the service where people share adventures. The Studio
//! uses this too. A build knows of one workshop or of none, and without one it
//! never asks anything of the network.

use bevy::prelude::*;
pub use ehttp::Request;
use ehttp::Response;
use package::listing::{Listing, Page, REASONS, Refusal, Report};
use serde::de::DeserializeOwned;
use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::opened::Desk;
use crate::play::Play;
use crate::saves::store;

/// Where the workshop is, if there is one: `JANK_WORKSHOP` when the game is
/// started, or else when it was built.
pub fn address() -> Option<String> {
    let set = std::env::var("JANK_WORKSHOP").ok();
    let address = set.or_else(|| option_env!("JANK_WORKSHOP").map(String::from))?;
    let address = address.trim().trim_end_matches('/');
    let web = address.starts_with("https://") || address.starts_with("http://");
    web.then(|| address.to_string())
}

/// Opens a page of the workshop in the browser.
pub fn show(page: &str) {
    #[cfg(target_os = "android")]
    let shown = crate::android::show(page).map_err(|e| e.to_string());
    #[cfg(not(target_os = "android"))]
    let shown = webbrowser::open(page).map_err(|e| e.to_string());
    if let Err(problem) = shown {
        error!("cannot show {page}: {problem}");
    }
}

/// Asks the workshop, and hands on the status and what it sent. Whatever goes
/// wrong comes in words for the person who asked.
pub fn ask(request: Request, done: impl FnOnce(Result<(u16, Vec<u8>), String>) + Send + 'static) {
    ehttp::fetch(request, move |answer| done(told(answer)));
}

fn told(answer: Result<Response, String>) -> Result<(u16, Vec<u8>), String> {
    let answer = answer.map_err(|problem| {
        warn!("no answer from the workshop: {problem}");
        "The workshop cannot be reached."
    })?;
    if answer.ok {
        return Ok((answer.status, answer.bytes));
    }
    let refusal = serde_json::from_slice::<Refusal>(&answer.bytes);
    Err(refusal.map_or_else(
        |_| format!("The workshop has a problem ({}).", answer.status),
        |r| r.problem,
    ))
}

pub fn read<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|problem| {
        warn!("the workshop said something else: {problem}");
        "The workshop speaks another language. A newer version of this program may help.".into()
    })
}

/// A request that carries this as JSON.
pub fn with<T: serde::Serialize>(request: Request, body: &T) -> Request {
    let mut request = request;
    // Another one is there already, and a second would be sent beside it.
    let kind = |(name, _): &(String, String)| !name.eq_ignore_ascii_case("Content-Type");
    request.headers.headers.retain(kind);
    request.headers.insert("Content-Type", "application/json");
    request.body = serde_json::to_vec(body).unwrap_or_default();
    request
}

/// What the player does in the workshop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    Open,
    /// The newest first, or those rated best.
    Best(bool),
    Later,
    Earlier,
    /// Look at one of them, by its place in the list.
    See(usize),
    Back,
    /// Bring it into the game.
    Fetch,
    /// Its page in the browser, where people rate it and sign in.
    Visit,
    /// Ask what is wrong with it.
    Report,
    Reason(usize),
    /// Never show anything by this creator again.
    Hide,
    ShowAll,
    Close,
}

enum Answer {
    /// To the question with this number.
    Found(u32, Result<Page, String>),
    Reported(Result<(), String>),
}

/// What the workshop showed so far.
#[derive(Resource)]
pub struct Shelf {
    address: String,
    found: Vec<Listing>,
    /// Pages asked for so far, and whether there are others.
    pages: u32,
    pub more: bool,
    pub best: bool,
    /// The first in the list that is on show.
    pub from: usize,
    /// How many are on show at once.
    pub room: usize,
    pub seen: Option<Listing>,
    pub reporting: bool,
    pub waits: bool,
    pub said: Option<String>,
    /// Creators whose work the player never wants to see.
    hidden: BTreeSet<String>,
    asked: u32,
    send: Sender<Answer>,
    answers: Mutex<Receiver<Answer>>,
}

const HIDDEN: &str = "hidden.list";

impl Shelf {
    fn new(address: String) -> Self {
        let (send, answers) = channel();
        let hidden = store::read(HIDDEN).and_then(|t| serde_json::from_str(&t).ok());
        Self {
            address,
            found: Vec::new(),
            pages: 0,
            more: false,
            best: false,
            from: 0,
            room: 5,
            seen: None,
            reporting: false,
            waits: false,
            said: None,
            hidden: hidden.unwrap_or_default(),
            asked: 0,
            send,
            answers: Mutex::new(answers),
        }
    }

    /// Without those by creators that the player hid.
    pub fn list(&self) -> Vec<&Listing> {
        let shown = |l: &&Listing| !self.hidden.contains(&l.author);
        self.found.iter().filter(shown).collect()
    }

    pub fn hides(&self) -> bool {
        !self.hidden.is_empty()
    }

    fn fresh(&mut self) {
        self.found.clear();
        (self.pages, self.from, self.more) = (0, 0, false);
        self.seen = None;
        self.reporting = false;
        self.ask_page();
    }

    fn ask_page(&mut self) {
        self.asked += 1;
        self.waits = true;
        let (asked, send) = (self.asked, self.send.clone());
        let url = format!(
            "{}/api/adventures?best={}&page={}",
            self.address, self.best, self.pages
        );
        self.pages += 1;
        ask(Request::get(url), move |answer| {
            let page = answer.and_then(|(_, bytes)| read(&bytes));
            // Nobody listens any more once the game closes.
            let _ = send.send(Answer::Found(asked, page));
        });
    }

    /// Asks for more while there is room to show it.
    fn fill(&mut self) {
        if !self.waits && self.more && self.list().len() < self.from + self.room {
            self.ask_page();
        }
    }

    fn take(&mut self, answer: Answer) {
        match answer {
            // The player has asked for something else since.
            Answer::Found(asked, _) if asked != self.asked => {}
            Answer::Found(_, answer) => {
                self.waits = false;
                match answer {
                    Ok(page) => {
                        // One moves to the next page when a new one comes in.
                        for new in page.listings {
                            if self.found.iter().all(|l| l.id != new.id) {
                                self.found.push(new);
                            }
                        }
                        self.more = page.more;
                        self.fill();
                    }
                    Err(problem) => self.said = Some(problem),
                }
            }
            Answer::Reported(Ok(())) => {
                self.said = Some("Reported. A moderator will look at it. Thank you.".into());
            }
            Answer::Reported(Err(problem)) => self.said = Some(problem),
        }
    }

    fn act(&mut self, stall: Stall, desk: &Desk) {
        self.said = None;
        match stall {
            Stall::Open => self.fresh(),
            Stall::Best(best) => {
                self.best = best;
                self.fresh();
            }
            Stall::Later => {
                self.from += self.room;
                self.fill();
            }
            Stall::Earlier => self.from = self.from.saturating_sub(self.room),
            Stall::See(place) => self.seen = self.list().get(place).copied().cloned(),
            Stall::Back if self.reporting => self.reporting = false,
            Stall::Back | Stall::Close => self.seen = None,
            Stall::Report => self.reporting = true,
            Stall::ShowAll => {
                self.hidden.clear();
                self.keep_hidden();
            }
            Stall::Fetch | Stall::Visit | Stall::Reason(_) | Stall::Hide => {
                self.act_on_seen(stall, desk);
            }
        }
    }

    fn act_on_seen(&mut self, stall: Stall, desk: &Desk) {
        let Some(seen) = &self.seen else { return };
        let one = format!("{}/api/adventures/{}", self.address, seen.id);
        match stall {
            Stall::Fetch => {
                self.said = Some("Fetching it...".into());
                desk.fetch(Request::get(format!("{one}/file")));
            }
            Stall::Visit => show(&format!("{}/a/{}", self.address, seen.id)),
            Stall::Reason(reason) => {
                self.reporting = false;
                let report = Report {
                    why: REASONS.get(reason).copied().unwrap_or_default().into(),
                    words: String::new(),
                };
                let request = Request::post(format!("{one}/reports"), Vec::new());
                let send = self.send.clone();
                ask(with(request, &report), move |answer| {
                    let _ = send.send(Answer::Reported(answer.map(|_| ())));
                });
            }
            _ => {
                self.hidden.insert(seen.author.clone());
                self.seen = None;
                self.from = 0;
                self.keep_hidden();
                self.fill();
            }
        }
    }

    fn keep_hidden(&mut self) {
        let text = serde_json::to_string(&self.hidden).unwrap_or_default();
        if let Err(problem) = store::write(HIDDEN, &text) {
            self.said = Some(format!("This cannot be remembered: {problem}"));
        }
    }
}

pub fn plugin(app: &mut App) {
    if let Some(address) = address() {
        app.insert_resource(Shelf::new(address))
            .add_systems(Update, tend.run_if(crate::playing));
        #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
        app.add_systems(Update, asked_for.before(tend));
    }
}

/// Desktop only: `--shop see,fetch` does what a player would do in the list,
/// each as soon as the workshop has answered.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn asked_for(shelf: Res<Shelf>, mut play: ResMut<Play>, mut done: Local<usize>) {
    if shelf.waits || shelf.pages == 0 || play.stall.is_some() {
        return;
    }
    let Some(asked) = crate::after("--shop") else {
        return;
    };
    let next = match asked.split(',').nth(*done) {
        Some("see") => Stall::See(0),
        Some("later") => Stall::Later,
        Some("best") => Stall::Best(true),
        Some("report") => Stall::Report,
        Some("reason") => Stall::Reason(0),
        Some("hide") => Stall::Hide,
        Some("fetch") => Stall::Fetch,
        _ => return,
    };
    *done += 1;
    play.stall = Some(next);
}

/// Does what the player asked for, and takes in what the workshop answered.
fn tend(mut shelf: ResMut<Shelf>, desk: Res<Desk>, mut play: ResMut<Play>) {
    if play.stall.is_some()
        && let Some(stall) = play.stall.take()
    {
        shelf.act(stall, &desk);
    }
    let answer = shelf.answers.lock().ok().and_then(|a| a.try_recv().ok());
    if let Some(answer) = answer {
        shelf.take(answer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listing(id: i64, author: &str) -> Listing {
        Listing {
            id,
            author: author.into(),
            ..default()
        }
    }

    fn shelf() -> Shelf {
        // Nothing listens there, so nothing is ever found by itself.
        Shelf::new("http://127.0.0.1:9".into())
    }

    fn page(listings: Vec<Listing>, more: bool) -> Result<Page, String> {
        Ok(Page { listings, more })
    }

    #[test]
    fn a_hidden_creator_stays_hidden() {
        let mut shelf = shelf();
        let desk = Desk::default();
        let all = vec![listing(3, "Ada"), listing(2, "Bo"), listing(1, "Ada")];
        shelf.take(Answer::Found(0, page(all, false)));
        shelf.act(Stall::See(0), &desk);
        shelf.act(Stall::Hide, &desk);
        assert!(shelf.seen.is_none() && shelf.hides());
        assert_eq!(shelf.list(), [&listing(2, "Bo")]);
        // The next time the game runs too.
        assert_eq!(super::Shelf::new(String::new()).hidden.len(), 1);
        shelf.act(Stall::ShowAll, &desk);
        assert_eq!(shelf.list().len(), 3);
    }

    #[test]
    fn a_late_answer_does_not_mix_two_lists() {
        let mut shelf = shelf();
        let desk = Desk::default();
        shelf.act(Stall::Open, &desk);
        let old = shelf.asked;
        shelf.act(Stall::Best(true), &desk);
        shelf.take(Answer::Found(old, page(vec![listing(1, "Ada")], false)));
        assert!(shelf.list().is_empty() && shelf.waits);
        let new = shelf.asked;
        let twice = vec![listing(1, "Ada"), listing(1, "Ada")];
        shelf.take(Answer::Found(new, page(twice, false)));
        assert_eq!(shelf.list().len(), 1);
        assert!(!shelf.waits);
    }

    #[test]
    fn more_is_asked_for_only_when_there_is_room() {
        let mut shelf = shelf();
        let full = (0..20).map(|i| listing(i, "Ada")).collect();
        shelf.act(Stall::Open, &Desk::default());
        shelf.take(Answer::Found(1, page(full, true)));
        for _ in 0..3 {
            shelf.act(Stall::Later, &Desk::default());
        }
        assert_eq!((shelf.from, shelf.asked), (15, 1));
        shelf.act(Stall::Later, &Desk::default());
        assert_eq!((shelf.from, shelf.asked, shelf.waits), (20, 2, true));
    }

    #[test]
    fn a_refusal_comes_in_the_words_of_the_workshop() {
        let answer = |status, body: &str| {
            Ok(Response {
                url: String::new(),
                ok: status < 300,
                status,
                status_text: String::new(),
                headers: Default::default(),
                bytes: body.into(),
            })
        };
        let refused = told(answer(422, r#"{"problem":"Too large."}"#));
        assert_eq!(refused, Err("Too large.".into()));
        assert!(told(answer(502, "<html>")).unwrap_err().contains("502"));
        assert!(told(Err("dns".into())).unwrap_err().contains("reached"));
        assert_eq!(told(answer(202, "x")), Ok((202, b"x".to_vec())));
    }
}
