//! The commands for the agents, in the settings.

use mrx_core::Agent;

use super::*;

const TYPED: &str = " x --a 'b c'\\ ";

impl Fixture {
    fn launch(&self, agent: Agent, cx: &mut TestAppContext) -> String {
        self.document(cx, |document| {
            document.session.launch_command(agent).to_owned()
        })
    }
}

#[gpui_kit::test]
async fn the_commands_of_agents_can_be_changed(cx: &mut TestAppContext) {
    let fixture = Fixture::new(cx).await;
    fixture.make_tall(cx);
    fixture.click("settings", cx);
    for (id, agent, default) in [
        ("launch-claude", Agent::Claude, "claude"),
        ("launch-codex", Agent::Codex, "codex"),
        ("launch-antigravity", Agent::Antigravity, "agy"),
        ("launch-qwen", Agent::Qwen, "qwen"),
        ("launch-opencode", Agent::OpenCode, "opencode"),
    ] {
        assert_eq!(fixture.value_of(id, cx), default);
        // Control characters would be keys for the shell. All the rest is as it was typed.
        fixture.replace_text(id, " x --a 'b c'\u{1b}\u{85}\\ ", cx);
        assert_eq!(fixture.launch(agent, cx), default, "not while it is typed");
        fixture.press("enter", cx);
        assert_eq!(fixture.launch(agent, cx), TYPED, "{id}");
        assert_eq!(fixture.value_of(id, cx), TYPED, "{id}");

        // Letter by letter this would take minutes.
        let long = gpui_kit::ClipboardItem::new_string("x".repeat(4097));
        cx.write_to_clipboard(long);
        fixture.replace_text(id, "", cx);
        fixture.press("ctrl-v", cx);
        fixture.press("enter", cx);
        assert!(fixture.texts(cx).contains("up to 4096 bytes"), "{id}");
        assert_eq!(fixture.launch(agent, cx), TYPED, "{id}");

        fixture.replace_text(id, " ", cx);
        fixture.press("enter", cx);
        assert_eq!(fixture.launch(agent, cx), default, "{id}");
        assert_eq!(fixture.value_of(id, cx), default, "{id}");
    }
    // Leaving the window is enough.
    fixture.replace_text("launch-qwen", "qwen --yolo", cx);
    fixture.press("escape", cx);
    assert!(!fixture.has_dialog(cx));
    assert_eq!(fixture.launch(Agent::Qwen, cx), "qwen --yolo");
}
