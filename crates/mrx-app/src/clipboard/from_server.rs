//! Text that a server wants on the clipboard, until somebody has said whether it may.

use std::rc::Rc;

use gpui_kit::{App, Window};
use mrx_core::Account;
use mrx_term::Copied;

use crate::double_click::Typing;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Allow,
    NotNow,
    Never,
}

/// What a tab has of it.
#[derive(Default)]
pub struct FromServer {
    question: Option<Question>,
    /// "Not now" counts for this login until the tab closes.
    not_now: Option<Account>,
}

/// There is no `Debug`: the text can be a secret.
struct Question {
    /// Only the last text.
    copied: Copied,
    account: Account,
    typing: Rc<Typing>,
}

impl FromServer {
    /// Nobody has allowed it to this login yet.
    pub fn ask(&mut self, copied: Copied, account: Account, window: &Window, cx: &mut App) {
        if self.not_now.as_ref() == Some(&account) {
            return;
        }
        match &mut self.question {
            Some(question) if question.account == account => question.copied = copied,
            question => {
                *question = Some(Question {
                    copied,
                    account,
                    typing: Typing::watch(window, cx),
                });
            }
        }
    }

    /// None: there is no question.
    pub fn typing(&self) -> Option<&Rc<Typing>> {
        self.question.as_ref().map(|question| &question.typing)
    }

    /// The question comes to the screen again, perhaps under a pointer that was about to click.
    pub fn appears(&mut self, window: &Window, cx: &mut App) {
        if let Some(question) = &mut self.question {
            question.typing = Typing::watch(window, cx);
        }
    }

    /// Gives the text and the login that has sent it.
    pub fn answer(&mut self, answer: Answer) -> Option<(Copied, Account)> {
        let Question {
            copied, account, ..
        } = self.question.take()?;
        if answer == Answer::NotNow {
            self.not_now = Some(account.clone());
        }
        Some((copied, account))
    }

    /// Somebody has decided for this login, here or in another tab.
    pub fn is_decided(&mut self, account: &Account) {
        self.question
            .take_if(|question| question.account == *account);
        self.not_now.take_if(|not_now| not_now == account);
    }

    /// Another connection begins, and the text was of the last one.
    pub fn forget(&mut self) {
        self.question = None;
    }
}
