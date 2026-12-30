//! What the agents say to `--version`, as the real ones have printed it.

use mrx_agent::hook::events::Version;
use mrx_agent_setup::Installed;
use mrx_core::Agent;

#[test]
fn every_agent_says_its_version_in_its_own_way() {
    use Agent::{Antigravity, Claude, Codex, OpenCode, Qwen};
    for (text, numbers, agent, is_too_old) in [
        ("2.1.358 (Claude Code)\n", (2, 1, 358), Claude, false),
        ("2.1.335 (Claude Code)\n", (2, 1, 335), Claude, false),
        ("2.1.334 (Claude Code)\n", (2, 1, 334), Claude, true),
        ("codex-cli 0.180.0\n", (0, 180, 0), Codex, false),
        ("codex-cli 0.165.0\n", (0, 165, 0), Codex, false),
        ("codex-cli 0.99.0\n", (0, 99, 0), Codex, true),
        ("codex-cli 0.165.0-alpha.3\n", (0, 165, 0), Codex, true),
        ("codex-cli 0.181.0-alpha.3\n", (0, 181, 0), Codex, false),
        ("1.6.6\n", (1, 6, 6), Antigravity, false),
        ("1.5.29\n", (1, 5, 29), Antigravity, true),
        ("v1.6.6+build.7\n", (1, 6, 6), Antigravity, false),
        ("0.35.0\n", (0, 35, 0), Qwen, false),
        ("0.26.8\n", (0, 26, 8), Qwen, true),
        ("opencode v2.7.0\n", (2, 7, 0), OpenCode, false),
        ("opencode v2.4.0\n", (2, 4, 0), OpenCode, false),
        // The releases before the second one say only the number.
        ("1.19.6\n", (1, 19, 6), OpenCode, true),
    ] {
        let installed = Installed::read(text).unwrap_or_else(|| panic!("{text}"));
        let (major, minor, patch) = numbers;
        let version = Version {
            major,
            minor,
            patch,
        };
        assert_eq!(installed.version, version);
        assert_eq!(installed.is_too_old(agent), is_too_old, "{text}");
    }
}

#[test]
fn a_text_without_a_version_has_none() {
    for text in [
        "",
        "2.1",
        "2.1.x",
        "2.1.3.4",
        "2..1",
        "+2.1.3",
        "2.1.3-",
        "2.1.99999999999",
        "command not found",
    ] {
        assert_eq!(Installed::read(text), None, "{text}");
    }
}
