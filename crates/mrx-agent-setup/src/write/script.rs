//! The text that runs on the server.

use mrx_agent::hook::script as hook;
use mrx_core::Agent;
use mrx_tmux::{Mark, Script, quote};
use zeroize::Zeroizing;

use super::{HookScript, Step};
use crate::PATHS;
use crate::find::name;

/// Changes one file after the other. Nothing runs if a part of this text is lost on its way.
/// `forget` are the agents that leave no state on the panes: those that are removed. One of them with
/// a step that fails keeps its states.
pub fn script(steps: &[Step], hook: HookScript, forget: &[Agent], mark: &Mark) -> Script {
    let mut parts: Vec<Zeroizing<String>> = Vec::new();
    let mut add = |text: String| parts.push(Zeroizing::new(text));
    add(format!("{{\nn={}\n", mark.as_str()));
    add(PATHS.to_owned());
    add(include_str!("lock.sh").to_owned());
    add(include_str!("files.sh").to_owned());
    add(include_str!("hook.sh").to_owned());
    add("if begin; then\n".to_owned());
    let ours = format!("new={}\n", quote::sh(hook::TEXT));
    if hook == HookScript::Write {
        add(ours.clone());
        add("put_script 2>/dev/null || ready=\n".to_owned());
    }
    for (index, step) in steps.iter().enumerate() {
        let (path, real) = (quote::sh(&step.path), quote::sh(&step.real));
        add(format!("path={path} shown={real}\n"));
        for (variable, there, text) in [("old", "had=1", &step.old), ("new", "gone=", &step.new)] {
            let text = text.as_ref().map(|text| std::str::from_utf8(text));
            match text {
                // Only text gets through `edit`.
                Some(text) => {
                    add(format!("{there} {variable}="));
                    add(quote::sh(text.unwrap_or_default()));
                }
                None if variable == "old" => add("had= old=".to_owned()),
                None if step.keeps_copy() => add("gone=1 spare=1 new=".to_owned()),
                None => add("gone=1 spare= new=".to_owned()),
            }
            add("\n".to_owned());
        }
        add(format!("change {index} {}\n", name(step.agent)));
    }
    if !forget.is_empty() {
        let agents: Vec<_> = forget.iter().map(|agent| name(*agent)).collect();
        add(format!("forget '{}' 2>/dev/null\n", agents.join(" ")));
    }
    if hook == HookScript::Remove {
        add(ours);
        add("remove_script 2>/dev/null\n".to_owned());
    }
    add("finish 2>/dev/null\nfi\n}".to_owned());
    let parts: Vec<_> = parts.iter().map(|part| part.as_str()).collect();
    Script::plain(mark, &parts)
}
