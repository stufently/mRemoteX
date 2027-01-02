//! The links of a program in tmux, such as an agent, come out of the terminal.

use std::time::Instant;

use mrx_term::{GridSize, Offers, TerminalModel};

use super::common::PATIENCE;
use super::stand::{SERVERS, Stand};

impl Stand {
    /// The screen of the client once it has this row.
    async fn drawn(&mut self, row: u16, text: &str) -> TerminalModel {
        let mut model = TerminalModel::new(GridSize::new(80, 24), 0, Offers::default());
        // What came right after the first line is lost.
        self.sh("tmux refresh-client -t \"$(tmux list-clients -F '#{client_tty}')\"")
            .await;
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            let reply = model.feed(&self.session.some_output().await);
            if !reply.is_empty() {
                self.session.handle.send(reply);
            }
            if model.screen().line_text(row) == text {
                return model;
            }
        }
        panic!("tmux 3.{}: not drawn", self.server.version.minor);
    }
}

/// The address behind a word comes from tmux 3.4 on. What is written is there in all versions, also
/// over several rows.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn a_link_in_tmux_is_one_in_the_terminal() {
    let long = format!("https://example.com/{}", "0123456789".repeat(20));
    for server in &SERVERS {
        let version = server.version;
        let mut stand = Stand::new(server).await;
        stand
            .sh(&format!(
                "printf '\\033]8;;https://example.com/docs\\033\\\\docs\\033]8;;\\033\\\\\\n{long}\\nend\\n' >~/t/text"
            ))
            .await;
        let key = stand.created("links", "clear; exec tail -f ~/t/text").await;
        stand.attached(&key).await;
        let model = stand.drawn(4, "end").await;
        assert_eq!(model.screen().line_text(0), "docs", "{version:?}");
        let address = |row| {
            let link = model.link_at(row, 0)?;
            Some((link.address.as_str().to_owned(), link.doubt))
        };
        let docs = ("https://example.com/docs".to_owned(), None);
        assert_eq!(
            address(0),
            (version.minor >= 4).then_some(docs),
            "{version:?}"
        );
        for row in 1..4 {
            assert_eq!(
                address(row),
                Some((long.clone(), None)),
                "{version:?} {row}"
            );
        }
        stand.stop_tmux().await;
    }
}
