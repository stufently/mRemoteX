//! Takes a picture to where it was pasted and looks whether the same program is still there.

use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{AsyncWindowContext, Entity, Image};
use mrx_agent_setup::picture::{self as server, Picture};
use mrx_ssh::{ExecError, ExecLimits, ExecOutput};
use mrx_tmux::front::{self, Front};
use mrx_tmux::{Mark, Script, SessionKey};
use tokio::sync::oneshot;

use crate::picture::{self, Problem, folder, path};
use crate::terminal_view::{Remote, TerminalView};
use crate::tmux::{POLL_LIMITS, new_mark};

/// 20 MB over a slow line.
const LIMITS: ExecLimits = ExecLimits {
    time: Duration::from_secs(300),
    bytes: 64 * 1024,
};
/// A server with room for few commands is busy with a poll for a moment.
const TRIES: usize = 3;
const PAUSE: Duration = Duration::from_secs(1);
/// How often to ask what is in front while a person types all the time.
const LOOKS: usize = 20;

type Answer = oneshot::Receiver<Result<ExecOutput, ExecError>>;

/// Who gets the path.
pub enum Reader {
    /// A program of this computer.
    Windows,
    Wsl,
    Server(Rc<dyn Remote>),
    /// The process of the client.
    Tmux(Rc<dyn Remote>, Option<u32>),
}

/// Where the picture was pasted.
pub struct Place {
    pub tab: u64,
    pub attempt: u64,
    pub session: Option<SessionKey>,
    pub reader: Reader,
    pub view: Entity<TerminalView>,
    /// As `TerminalView::keys_sent`.
    pub keys: usize,
}

/// The path, ready to paste, and whether the same program is still in front.
pub struct Saved {
    pub path: String,
    pub is_same: bool,
}

/// A question what the client of tmux shows.
pub struct Look(Option<(Mark, Answer)>);

impl Look {
    pub fn begin(remote: &Rc<dyn Remote>) -> Self {
        Self(new_mark().map(|mark| {
            let script = front::script(&mark);
            let answer = remote.exec(script.command, script.stdin, POLL_LIMITS);
            (mark, answer)
        }))
    }

    async fn end(self, client: u32) -> Option<Front> {
        let (mark, answer) = self.0?;
        front::read(client, &mark, &answer.await.ok()?.ok()?.stdout)
    }
}

impl Place {
    pub async fn send(
        &self,
        image: Image,
        look: Option<(Look, u32)>,
        cx: &mut AsyncWindowContext,
    ) -> Result<Saved, Problem> {
        let before = match look {
            // After a key nobody knows what was in front at the paste.
            Some((look, client)) => look.end(client).await.filter(|_| self.has_stayed(cx)),
            None => None,
        };
        let work = cx.background_executor().clone();
        let prepared = work.spawn(async { picture::prepare(image) }).await?;
        let (remote, client) = match &self.reader {
            Reader::Windows | Reader::Wsl => {
                let is_wsl = matches!(self.reader, Reader::Wsl);
                let saving = async move { save_here(&prepared, is_wsl) };
                let path = work.spawn(saving).await?;
                return Ok(self.saved(path, self.has_stayed(cx)));
            }
            Reader::Server(remote) => (remote, None),
            Reader::Tmux(remote, client) => (remote, *client),
        };
        let path = path::posix(&send(remote, &prepared, cx).await?);
        let is_same = match &self.reader {
            Reader::Tmux(..) => match before.zip(client) {
                Some((before, client)) => self.still_shows(&before, remote, client, cx).await,
                None => false,
            },
            _ => self.has_stayed(cx),
        };
        Ok(self.saved(path, is_same))
    }

    fn saved(&self, path: String, is_same: bool) -> Saved {
        Saved { path, is_same }
    }

    /// Nobody knows what is in front without tmux. Typed text leaves it there.
    fn has_stayed(&self, cx: &AsyncWindowContext) -> bool {
        self.view.read_with(cx, |view, _| view.keys_sent()) == self.keys
    }

    /// Asks again if a person has sent something meanwhile: that can be a key of tmux on its way.
    async fn still_shows(
        &self,
        before: &Front,
        remote: &Rc<dyn Remote>,
        client: u32,
        cx: &AsyncWindowContext,
    ) -> bool {
        let inputs = || self.view.read_with(cx, |view, _| view.inputs());
        for _ in 0..LOOKS {
            let sent = inputs();
            let now = Look::begin(remote).end(client).await;
            if inputs() == sent {
                return now.as_ref() == Some(before);
            }
        }
        false
    }
}

/// The path on the server, as it is.
async fn send(
    remote: &Rc<dyn Remote>,
    picture: &Picture,
    cx: &AsyncWindowContext,
) -> Result<String, Problem> {
    let mark = new_mark().ok_or(Problem::Command(ExecError::Lost))?;
    let Script { command, stdin } = server::script(picture, &mark);
    for attempt in 1.. {
        let answer = remote.exec(command, stdin.clone(), LIMITS).await;
        match answer.unwrap_or(Err(ExecError::Lost)) {
            // Nothing has run.
            Err(ExecError::NoChannel) if attempt < TRIES => {
                cx.background_executor().timer(PAUSE).await;
            }
            Err(error) => return Err(Problem::Command(error)),
            Ok(output) => {
                let path = server::read(picture.kind, &mark, &output.stdout);
                return path.map_err(Problem::Server);
            }
        }
    }
    unreachable!("the last try returns")
}

fn save_here(picture: &Picture, is_wsl: bool) -> Result<String, Problem> {
    let folder = folder::usual();
    if is_wsl && folder.to_str().and_then(path::wsl).is_none() {
        return Err(Problem::NoWslPath);
    }
    let saved = folder::save(&folder, picture).map_err(|_| Problem::NotSavedHere)?;
    let saved = saved.to_str().ok_or(Problem::NotSavedHere)?;
    match is_wsl {
        true => path::wsl(saved)
            .map(|path| path::posix(&path))
            .ok_or(Problem::NoWslPath),
        false => Ok(path::windows(saved)),
    }
}
