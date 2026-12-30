//! A server that is full of agents.

use mrx_tmux::poll;

use super::stand::{SERVERS, Stand, mark};

/// The answer must stay far from the limit of 1 MB: more of it would be no answer at all.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs tests/fixture"]
async fn the_answer_about_two_hundred_agents_is_short() {
    let stand = Stand::new(&SERVERS[4]).await;
    stand
        .sh(r#"cat >~/t/agent <<'END'
stat=$(cat /proc/$$/stat); set -- ${stat##*) }
tmux set-option -p -t "$TMUX_PANE" @mremotex_status \
    "1:$(date +%s)000000000:claude:blocked:permission:$$:${20}"
read -r line
END
for i in $(seq 50); do
tmux new-session -d -x 200 -y 50 -s "a session of some project $i" "exec bash ~/t/agent"
for j in 1 2 3; do
tmux split-window -d -t "=a session of some project $i:" "exec bash ~/t/agent"
tmux select-layout -t "=a session of some project $i:" tiled; done; done >/dev/null
i=0; until [ "$(tmux list-panes -a -F '#{@mremotex_status}' | grep -c :)" = 200 ]
do i=$((i+1)); [ $i -lt 400 ]; sleep 0.05; done"#)
        .await;
    let mark = mark();
    let output = stand.exec(poll::script(&mark)).await;
    let found = poll::read(&mark, &output.stdout, &output.stderr).unwrap();
    let panes = found.sessions.iter().flat_map(|session| &session.panes);
    let reports = panes.filter(|pane| pane.raw.is_some()).count();
    assert_eq!((found.sessions.len(), reports), (50, 200));
    assert!(output.stdout.len() < 256 * 1024, "{}", output.stdout.len());
    stand.stop_tmux().await;
}
