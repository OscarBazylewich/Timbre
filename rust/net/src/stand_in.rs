//! The stand-in for the internet in tests (what the Python tests did by standing in for databases._get): it serves the
//! answers a test gives it, by address, and keeps every address it was asked for. An address it has no answer for
//! fails with "no internet in the tests". `hold` makes every fetch wait until `release`, so a test can act while a
//! fetch is under way and know it is (`waiting`).

use std::collections::HashMap;
use std::sync::{Condvar, Mutex};

use crate::{Fetch, Kind, Limits, NetError, Page};

/// What the stand-in answers for an address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// This text, from this address in the end (the address asked, unless the page moved).
    Page(Page),
    /// This failure.
    Fails(NetError),
}

#[derive(Default)]
struct Gate {
    held: bool,
    waiting: usize,
}

#[derive(Default)]
pub struct StandIn {
    answers: Mutex<HashMap<String, Answer>>,
    asked: Mutex<Vec<String>>,
    gate: Mutex<Gate>,
    moved: Condvar,
}

impl StandIn {
    pub fn new() -> StandIn {
        StandIn::default()
    }

    /// The page at `url` is this text.
    pub fn page(&self, url: &str, text: &str) {
        self.answer(url, Answer::Page(Page { text: text.to_owned(), url: url.to_owned() }));
    }

    /// The page at `url` is this text, sent from `from` (the address it moved to).
    pub fn moved(&self, url: &str, text: &str, from: &str) {
        self.answer(url, Answer::Page(Page { text: text.to_owned(), url: from.to_owned() }));
    }

    /// Fetching `url` fails so.
    pub fn fails(&self, url: &str, kind: Kind, words: &str) {
        self.answer(url, Answer::Fails(NetError::new(kind, words)));
    }

    pub fn answer(&self, url: &str, answer: Answer) {
        self.answers.lock().unwrap_or_else(|e| e.into_inner()).insert(url.to_owned(), answer);
    }

    /// Every address asked for so far, in order.
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Every fetch from now on waits until `release`.
    pub fn hold(&self) {
        self.gate.lock().unwrap_or_else(|e| e.into_inner()).held = true;
    }

    /// The waiting fetches go on, and the next ones don't wait.
    pub fn release(&self) {
        self.gate.lock().unwrap_or_else(|e| e.into_inner()).held = false;
        self.moved.notify_all();
    }

    /// Waits until `n` fetches wait at the hold (Err after `limit`, with how many did).
    pub fn wait_for_waiting(&self, n: usize, limit: std::time::Duration) -> Result<(), usize> {
        let gate = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        let (gate, _) =
            self.moved.wait_timeout_while(gate, limit, |g| g.waiting < n).unwrap_or_else(|e| e.into_inner());
        if gate.waiting >= n { Ok(()) } else { Err(gate.waiting) }
    }
}

impl Fetch for StandIn {
    fn get(&self, url: &str, _limits: &Limits, _user_agent: &str) -> Result<Page, NetError> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).push(url.to_owned());
        let mut gate = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        if gate.held {
            gate.waiting += 1;
            self.moved.notify_all();
            gate = self.moved.wait_while(gate, |g| g.held).unwrap_or_else(|e| e.into_inner());
            gate.waiting -= 1;
        }
        drop(gate);
        match self.answers.lock().unwrap_or_else(|e| e.into_inner()).get(url) {
            Some(Answer::Page(p)) => Ok(p.clone()),
            Some(Answer::Fails(e)) => Err(e.clone()),
            None => Err(NetError::new(Kind::Failed, "no internet in the tests")),
        }
    }
}
