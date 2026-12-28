//! What the servers have said to saved passwords. The logins write it and read it, each on a thread
//! of its own, so the window cannot be late.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mrx_core::Account;
use parking_lot::Mutex;
use secrecy::{ExposeSecret as _, SecretString};

/// A password that was refused. No `Debug`.
struct Refused {
    account: Account,
    password: SecretString,
    times: usize,
}

/// Every password that was refused, until the program ends: somebody can save the same one again.
#[derive(Clone, Default)]
pub struct Known(Arc<Mutex<Vec<Refused>>>);

impl Known {
    /// For a login that begins now and has this saved password.
    pub fn verdict(&self, account: Account, password: SecretString) -> Verdict {
        let before = self.times(&account, &password);
        Verdict(Arc::new(Notes {
            saved: Some(Saved {
                account,
                password,
                known: self.clone(),
                before,
            }),
            is_news: AtomicBool::new(false),
        }))
    }

    pub fn accounts(&self) -> Vec<Account> {
        let known = self.0.lock();
        known.iter().map(|known| known.account.clone()).collect()
    }

    /// Whether this is so for a refused password of the account.
    pub fn any(&self, account: &Account, is: impl Fn(&SecretString) -> bool) -> bool {
        let known = self.0.lock();
        let mut known = known.iter().filter(|known| known.account == *account);
        known.any(|known| is(&known.password))
    }

    fn times(&self, account: &Account, password: &SecretString) -> usize {
        let known = self.0.lock();
        let mut known = known.iter();
        let same = known.find(|known| known.is(account, password));
        same.map_or(0, |known| known.times)
    }

    fn add(&self, account: &Account, password: &SecretString) {
        let mut known = self.0.lock();
        match known.iter_mut().find(|known| known.is(account, password)) {
            Some(known) => known.times += 1,
            None => known.push(Refused {
                account: account.clone(),
                password: password.clone(),
                times: 1,
            }),
        }
    }
}

impl Refused {
    fn is(&self, account: &Account, password: &SecretString) -> bool {
        self.account == *account && is_same(&self.password, password)
    }
}

/// One login and its saved password.
#[derive(Clone, Default)]
pub struct Verdict(Arc<Notes>);

#[derive(Default)]
struct Notes {
    /// None: there is no saved password, or nobody would send it again.
    saved: Option<Saved>,
    /// This login was refused, and the window does not know it yet.
    is_news: AtomicBool,
}

struct Saved {
    account: Account,
    password: SecretString,
    known: Known,
    /// How often it was refused before this login: a person may try it once more.
    before: usize,
}

impl Verdict {
    pub fn refused(&self) {
        if let Some(saved) = &self.0.saved {
            saved.known.add(&saved.account, &saved.password);
            self.0.is_news.store(true, Ordering::Release);
        }
    }

    /// The login asks this just before it sends the password.
    pub fn may_send_saved(&self) -> bool {
        let saved = self.0.saved.as_ref();
        saved.is_none_or(|saved| saved.known.times(&saved.account, &saved.password) == saved.before)
    }

    pub fn saved(&self) -> Option<(&Account, &SecretString)> {
        let saved = self.0.saved.as_ref()?;
        Some((&saved.account, &saved.password))
    }

    /// Gives `true` once for each refusal.
    pub fn take_news(&self) -> bool {
        self.0.is_news.swap(false, Ordering::Acquire)
    }

    /// Nobody else can note anything any more.
    pub fn is_over(&mut self) -> bool {
        Arc::get_mut(&mut self.0).is_some()
    }
}

pub fn is_same(one: &SecretString, other: &SecretString) -> bool {
    one.expose_secret() == other.expose_secret()
}
