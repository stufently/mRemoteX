//! What somebody selects in tmux comes out of the terminal, with the settings that tmux has by
//! itself.

use std::time::Instant;

use mrx_term::{Copied, GridSize, Offers, TerminalModel};

use super::common::PATIENCE;
use super::stand::{SERVERS, Stand};

impl Stand {
    /// The next text for the clipboard. The terminal answers what tmux asks it.
    async fn copied(&mut self, model: &mut TerminalModel) -> String {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            let output = self.session.some_output().await;
            let reply = model.feed(&output);
            if !reply.is_empty() {
                self.session.handle.send(reply);
            }
            match model.take_copied() {
                Some(Copied::Text(text)) => return text,
                Some(Copied::TooLong) => panic!("too long"),
                None => {}
            }
        }
        panic!("tmux 3.{}: nothing", self.server.version.minor);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn selected_text_comes_out_of_the_terminal() {
    const TEXT: &str = "скопировано: 漢, it's \"x\";";
    for server in &SERVERS {
        let version = server.version;
        let mut stand = Stand::new(server).await;
        stand
            .sh(&format!("cat >~/t/text <<'END'\n{TEXT}\nEND"))
            .await;
        let key = stand
            .created("copying", "clear; exec tail -f ~/t/text")
            .await;
        stand.attached(&key).await;
        let offers = Offers {
            clipboard: true,
            ..Offers::default()
        };
        let mut model = TerminalModel::new(GridSize::new(80, 24), 0, offers);
        let copies = [
            ("copy-selection-and-cancel", ""),
            ("copy-pipe-and-cancel", "'cat >~/t/piped'"),
        ];
        for (copy, pipe) in copies {
            let script = format!(
                "i=0; until tmux capture-pane -p -t '$0' | head -n 1 | grep -q '^ско'\n\
                 do i=$((i+1)); [ $i -lt 200 ]; sleep 0.05; done\n\
                 tmux copy-mode -t '$0'\n\
                 for step in top-line start-of-line begin-selection end-of-line; do\n\
                 tmux send-keys -t '$0' -X $step; done\n\
                 tmux send-keys -t '$0' -X {copy} {pipe}"
            );
            stand.sh(&script).await;
            let copied = stand.copied(&mut model).await;
            assert_eq!(copied, TEXT, "{version:?} {copy}");
        }
        assert_eq!(stand.file("~/t/piped").await, TEXT, "{version:?}");
        stand.stop_tmux().await;
    }
}
