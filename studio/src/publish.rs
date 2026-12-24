//! The window that publishes in the workshop. Signing in happens in the
//! browser, so the Studio never sees a password. It is signed in only as long
//! as it is open: what proves it is never written down.

use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use app::workshop::{self, Request, ask, read, with};
use bevy::platform::time::Instant;
use bevy::prelude::Resource;
use bevy_egui::egui::{self, RichText, Ui};
use package::Package;
use package::listing::{Claim, Me, Mine, Session, State, code};
use sha2::{Digest, Sha256};

/// How often to ask whether the person has signed in.
const EVERY: Duration = Duration::from_secs(2);

enum Answer {
    /// To the secret with this hash. Nothing until somebody has signed in.
    Claimed(String, Result<Option<String>, String>),
    Me(Result<Me, String>),
    Published(Result<Mine, String>),
    Removed(Result<(), String>),
}

/// The browser has been asked to sign in, and will show the code of this hash.
struct Asked {
    secret: String,
    hash: String,
    /// When to ask again, unless a question is out.
    next: Option<Instant>,
}

#[derive(Resource)]
pub struct Stand {
    /// Without one there is nowhere to publish.
    address: Option<String>,
    pub open: bool,
    asked: Option<Asked>,
    token: Option<String>,
    me: Option<Me>,
    /// Whether an answer is on its way.
    busy: bool,
    said: Option<String>,
    /// What the next one is a newer version of, once chosen.
    of: Option<Option<i64>>,
    /// Asked whether to delete this one.
    sure: Option<i64>,
    send: Sender<Answer>,
    answers: Mutex<Receiver<Answer>>,
}

impl Default for Stand {
    fn default() -> Self {
        let (send, answers) = channel();
        Self {
            address: workshop::address(),
            open: false,
            asked: None,
            token: None,
            me: None,
            busy: false,
            said: None,
            of: None,
            sure: None,
            send,
            answers: Mutex::new(answers),
        }
    }
}

fn hash(secret: &str) -> String {
    let hash = Sha256::digest(secret.as_bytes());
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// Nobody can guess it.
fn secret() -> Result<String, String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| format!("This computer gives no secrets: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

impl Stand {
    pub fn exists(&self) -> bool {
        self.address.is_some()
    }

    /// An answer comes without any event that would wake the window.
    pub fn waits(&self) -> bool {
        self.busy || self.asked.is_some()
    }

    fn at(&self, path: &str) -> String {
        format!("{}{path}", self.address.as_deref().unwrap_or_default())
    }

    fn sign_in(&mut self) {
        self.said = None;
        match secret() {
            Ok(secret) => {
                let hash = hash(&secret);
                workshop::show(&self.at(&format!("/sign-in?app={hash}")));
                let next = Some(Instant::now() + EVERY);
                self.asked = Some(Asked { secret, hash, next });
            }
            Err(problem) => self.said = Some(problem),
        }
    }

    /// As the person who signed in.
    fn own(&self, mut request: Request) -> Request {
        if let Some(token) = &self.token {
            let bearer = format!("Bearer {token}");
            request.headers.insert("Authorization", bearer);
        }
        request
    }

    /// Asks, and hands on what comes back as one of our answers.
    fn send(
        &mut self,
        request: Request,
        answer: impl FnOnce(Result<Vec<u8>, String>) -> Answer + Send + 'static,
    ) {
        self.busy = true;
        let send = self.send.clone();
        ask(request, move |came| {
            // Nobody listens any more once the Studio closes.
            let _ = send.send(answer(came.map(|(_, bytes)| bytes)));
        });
    }

    fn ask_me(&mut self) {
        let request = self.own(Request::get(self.at("/api/me")));
        self.send(request, |came| Answer::Me(came.and_then(|b| read(&b))));
    }

    fn sign_out(&mut self) {
        let request = self.own(Request::delete(&self.at("/api/session")));
        ask(request, |_| {});
        (self.token, self.me, self.of, self.sure) = (None, None, None, None);
        (self.busy, self.said) = (false, None);
    }

    fn publish(&mut self, package: &Package, of: Option<i64>) {
        self.said = None;
        let bytes = match package.write() {
            Ok(bytes) => bytes,
            Err(problem) => {
                self.said = Some(problem);
                return;
            }
        };
        let of = of.map_or(String::new(), |id| format!("?of={id}"));
        let url = self.at(&format!("/api/adventures{of}"));
        let mut request = self.own(Request::post(url, bytes));
        // A large file on a slow line.
        request.timeout = Some(Duration::from_secs(600));
        self.send(request, |came| {
            Answer::Published(came.and_then(|b| read(&b)))
        });
    }

    fn remove(&mut self, id: i64) {
        self.said = None;
        let url = self.at(&format!("/api/adventures/{id}"));
        let request = self.own(Request::delete(&url));
        self.send(request, |came| Answer::Removed(came.map(|_| ())));
    }

    /// Takes in what has arrived, and asks what has to be asked.
    pub fn tend(&mut self) {
        let answers = self.answers.lock();
        let all: Vec<Answer> = answers.map(|a| a.try_iter().collect()).unwrap_or_default();
        all.into_iter().for_each(|answer| self.take(answer));
        if let Some(asked) = &mut self.asked
            && asked.next.is_some_and(|next| Instant::now() >= next)
        {
            asked.next = None;
            let (secret, hash) = (asked.secret.clone(), asked.hash.clone());
            let request = Request::post(self.at("/api/session"), Vec::new());
            let send = self.send.clone();
            ask(with(request, &Claim { secret }), move |came| {
                let token = came.and_then(|(status, bytes)| match status {
                    200 => read(&bytes).map(|s: Session| Some(s.token)),
                    _ => Ok(None),
                });
                let _ = send.send(Answer::Claimed(hash, token));
            });
        }
    }

    fn take(&mut self, answer: Answer) {
        match answer {
            Answer::Claimed(hash, token) => {
                let Some(asked) = &mut self.asked else { return };
                if asked.hash != hash {
                    return;
                }
                match token {
                    Ok(None) => asked.next = Some(Instant::now() + EVERY),
                    Ok(Some(token)) => {
                        self.asked = None;
                        self.token = Some(token);
                        self.ask_me();
                    }
                    Err(problem) => {
                        self.asked = None;
                        self.said = Some(problem);
                    }
                }
            }
            // It may be about someone who has signed out since.
            _ if self.token.is_none() => {}
            Answer::Me(answer) => {
                self.busy = false;
                match answer {
                    Ok(me) => self.me = Some(me),
                    Err(problem) => self.said = Some(problem),
                }
            }
            Answer::Published(Ok(mine)) => {
                let what = &mine.listing;
                self.said = Some(match mine.state {
                    State::Waiting => format!(
                        "{} arrived. Others see it once a moderator has looked at it.",
                        what.name
                    ),
                    _ => format!("{} is published, as version {}.", what.name, what.version),
                });
                // The next one is most likely to be another version of it.
                self.of = Some(Some(what.id));
                self.ask_me();
            }
            Answer::Removed(Ok(())) => {
                self.of = None;
                self.said = Some("It is deleted.".into());
                self.ask_me();
            }
            Answer::Published(Err(problem)) | Answer::Removed(Err(problem)) => {
                self.busy = false;
                self.said = Some(problem);
            }
        }
    }

    /// What the next one is a newer version of: what the person chose, or else
    /// their adventure with the same name.
    fn of(&self, name: &str) -> Option<i64> {
        let mine = self.me.iter().flat_map(|me| &me.mine);
        let same = || {
            let mut same = mine.filter(|m| m.listing.name == name && m.state != State::Down);
            same.next().map(|m| m.listing.id)
        };
        self.of.unwrap_or_else(same)
    }

    /// Shows the window, and publishes what `package` makes if the person says so.
    /// `ready` is whether it can be played.
    pub fn show(&mut self, ctx: &egui::Context, ready: bool, package: impl FnOnce() -> Package) {
        let mut open = self.open;
        egui::Window::new("Workshop")
            .open(&mut open)
            .default_width(420.0)
            .default_pos([640.0, 60.0])
            .collapsible(false)
            .show(ctx, |ui| {
                if self.asked.is_some() {
                    self.show_code(ui);
                } else if self.token.is_none() {
                    ui.label("Share your adventure, so that others can find and play it.");
                    if ui.button("Sign in with the browser").clicked() {
                        self.sign_in();
                    }
                } else {
                    self.show_own(ui, ready, package());
                }
                if self.busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Asking the workshop...");
                    });
                }
                if let Some(said) = &self.said {
                    ui.separator();
                    ui.label(RichText::new(said).strong());
                }
            });
        self.open = open;
    }

    fn show_code(&mut self, ui: &mut Ui) {
        let Some(asked) = &self.asked else { return };
        let hash = asked.hash.clone();
        ui.label("Sign in in the browser. Let the Studio in only if it shows this code:");
        ui.label(RichText::new(code(&hash)).monospace().size(26.0));
        ui.horizontal(|ui| {
            if ui.button("Show the page again").clicked() {
                workshop::show(&self.at(&format!("/sign-in?app={hash}")));
            }
            if ui.button("Cancel").clicked() {
                self.asked = None;
            }
        });
    }

    fn show_own(&mut self, ui: &mut Ui, ready: bool, package: Package) {
        let Some(me) = self.me.clone() else {
            ui.horizontal(|ui| {
                if ui.button("Ask again").clicked() {
                    self.said = None;
                    self.ask_me();
                }
                if ui.button("Sign out").clicked() {
                    self.sign_out();
                }
            });
            return;
        };
        ui.horizontal(|ui| {
            ui.label(format!("Signed in as {}.", me.name));
            if ui.button("Sign out").clicked() {
                self.sign_out();
            }
            if ui.button("Rules").clicked() {
                workshop::show(&self.at("/rules"));
            }
        });
        ui.separator();
        self.show_new(ui, &me, ready, &package);
        if !me.mine.is_empty() {
            ui.separator();
            ui.label(RichText::new("What you published").strong());
            egui::ScrollArea::vertical()
                .max_height(260.0)
                .show(ui, |ui| {
                    for mine in &me.mine {
                        self.show_mine(ui, mine);
                    }
                });
        }
    }

    fn show_new(&mut self, ui: &mut Ui, me: &Me, ready: bool, package: &Package) {
        let adventure = &package.adventure;
        ui.label(RichText::new(format!("Publish “{}” as", adventure.name)).strong());
        let mut of = self.of(&adventure.name);
        ui.radio_value(&mut of, None, "a new adventure");
        // What a moderator took down stays down.
        for mine in me.mine.iter().filter(|m| m.state != State::Down) {
            let l = &mine.listing;
            let text = format!("version {} of {}", l.version + 1, l.name);
            ui.radio_value(&mut of, Some(l.id), text);
        }
        if of != self.of(&adventure.name) {
            self.of = Some(of);
        }
        let licence = match adventure.licence.trim() {
            "" => "It needs a licence, so that others know what they may do with it. \
                   Choose one under About."
                .into(),
            licence => format!("Its licence: {licence}."),
        };
        ui.label(licence);
        let licensed = !adventure.licence.trim().is_empty();
        let can = ready && licensed && !self.busy;
        let publish = ui.add_enabled(can, egui::Button::new("Publish for everybody"));
        let why = match (ready, licensed) {
            (false, _) => "Fix the errors of the adventure first",
            (_, false) => "Choose a licence first",
            _ => "The workshop has not answered yet",
        };
        if publish.on_disabled_hover_text(why).clicked() {
            self.publish(package, of);
        }
    }

    fn show_mine(&mut self, ui: &mut Ui, mine: &Mine) {
        let l = &mine.listing;
        let state = match mine.state {
            State::Shown => "published",
            State::Waiting => "waiting for a moderator",
            State::Down => "taken down",
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&l.name).strong());
            ui.label(format!(
                "version {}, {state}, downloaded {} times",
                l.version, l.downloads
            ));
            if let Some(tenths) = l.rating() {
                ui.label(format!("{}.{} of 5 stars", tenths / 10, tenths % 10));
            }
            if self.sure == Some(l.id) {
                ui.label("Delete it for everybody?");
                if ui.button("Delete").clicked() {
                    self.sure = None;
                    self.remove(l.id);
                }
                if ui.button("Keep").clicked() {
                    self.sure = None;
                }
            } else {
                if ui.button("Its page").clicked() {
                    workshop::show(&self.at(&format!("/a/{}", l.id)));
                }
                if ui.button("Delete...").clicked() {
                    self.sure = Some(l.id);
                }
            }
        });
        if !mine.why.is_empty() {
            ui.label(RichText::new(&mine.why).color(ui.visuals().warn_fg_color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use package::listing::Listing;

    fn stand() -> Stand {
        Stand {
            // Nothing listens there.
            address: Some("http://127.0.0.1:9".into()),
            ..Stand::default()
        }
    }

    fn mine(id: i64, name: &str, state: State) -> Mine {
        let listing = Listing {
            id,
            name: name.into(),
            version: 1,
            ..Listing::default()
        };
        let why = String::new();
        Mine {
            listing,
            state,
            why,
        }
    }

    #[test]
    fn it_offers_a_new_version_of_what_has_the_same_name() {
        let mut stand = stand();
        assert_eq!(stand.of("Troy"), None);
        stand.token = Some("t".into());
        let all = vec![
            mine(1, "Troy", State::Down),
            mine(2, "Troy", State::Shown),
            mine(3, "Pylos", State::Shown),
        ];
        let name = "Ada".into();
        stand.take(Answer::Me(Ok(Me { name, mine: all })));
        assert_eq!(stand.of("Troy"), Some(2));
        assert_eq!(stand.of("Argos"), None);
        // What the person says goes first.
        stand.of = Some(None);
        assert_eq!(stand.of("Troy"), None);
        // Afterwards the next version of the same.
        stand.take(Answer::Published(Ok(mine(4, "Troy", State::Waiting))));
        assert_eq!(stand.of("Troy"), Some(4));
        assert!(stand.said.unwrap().contains("moderator"));
    }

    #[test]
    fn an_answer_to_a_sign_in_that_was_given_up_counts_for_nothing() {
        let mut stand = stand();
        stand.take(Answer::Claimed("old".into(), Ok(Some("token".into()))));
        assert!(stand.token.is_none());
        let next = None;
        let (secret, hash) = ("s".into(), "new".into());
        stand.asked = Some(Asked { secret, hash, next });
        stand.take(Answer::Claimed("old".into(), Ok(Some("token".into()))));
        assert!(stand.token.is_none());
        stand.take(Answer::Claimed("new".into(), Ok(None)));
        assert!(stand.asked.as_ref().unwrap().next.is_some());
        stand.take(Answer::Claimed("new".into(), Ok(Some("token".into()))));
        assert!(stand.token.is_some() && stand.asked.is_none());
        stand.sign_out();
        stand.take(Answer::Me(Err("late".into())));
        assert!(stand.said.is_none());
    }

    /// With a workshop at `JANK_WORKSHOP`, and somebody who lets in the app
    /// whose hash is written to `JANK_LET_IN`.
    #[test]
    #[ignore = "needs a workshop"]
    fn it_publishes_in_a_workshop() {
        fn until(stand: &mut Stand, done: impl Fn(&Stand) -> bool) {
            for _ in 0..200 {
                stand.tend();
                if done(stand) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            panic!("it takes too long: {:?}", stand.said);
        }
        let mut stand = Stand::default();
        let secret = secret().unwrap();
        let hash = hash(&secret);
        std::fs::write(std::env::var("JANK_LET_IN").unwrap(), &hash).unwrap();
        let next = Some(Instant::now());
        stand.asked = Some(Asked { secret, hash, next });
        until(&mut stand, |s| s.me.is_some() && !s.busy);
        let before = stand.me.as_ref().unwrap().mine.len();

        let mut adventure = crate::starter();
        adventure.name = "Published by a test".into();
        adventure.licence = "CC BY 4.0".into();
        let package = Package::new(adventure, app::sound::shipped());
        stand.publish(&package, None);
        until(&mut stand, |s| !s.busy);
        let id = stand.of("").unwrap_or_else(|| panic!("{:?}", stand.said));
        stand.publish(&package, Some(id));
        until(&mut stand, |s| !s.busy);
        let all = stand.me.clone().unwrap().mine;
        let new = all.iter().find(|m| m.listing.id == id).unwrap();
        assert_eq!((all.len(), new.listing.version), (before + 1, 2));

        stand.remove(id);
        until(&mut stand, |s| !s.busy);
        assert_eq!(stand.me.as_ref().unwrap().mine.len(), before);
        stand.token = Some("wrong".into());
        stand.publish(&package, None);
        until(&mut stand, |s| !s.busy);
        assert_ne!(stand.said.as_deref(), Some("It is deleted."));
    }
}
