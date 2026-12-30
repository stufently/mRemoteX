//! Finds our entries among those of others.

use jsonc_parser::ast::{Array, Object, ObjectProp, Value};
use mrx_agent::hook::events::{self, HookEvent};
use mrx_core::Agent;

use super::json::{Json, only};
use super::ours::{has_matcher, is_exact, is_ours};
use super::{Refused, Setup};

/// The place of a hook of ours.
pub(super) struct Entry {
    /// The number of the event in `Entries::events`.
    pub event: usize,
    /// In the list of the event.
    pub element: usize,
    /// In the group. None: the event has no groups, and the element is the hook.
    pub hook: Option<usize>,
    /// Not what this version writes, or once too often.
    pub is_stale: bool,
}

pub(super) struct Entries<'j, 'a> {
    pub agent: Agent,
    /// The property with all events, and its number in the root.
    pub holder: Option<(usize, &'j ObjectProp<'a>)>,
    pub events: &'j [ObjectProp<'a>],
    pub found: Vec<Entry>,
    /// Without an entry in the file.
    pub missing: Vec<&'static HookEvent>,
}

/// The name of the property. In the file of Antigravity everybody has a group with a name.
pub(super) fn holder(agent: Agent) -> &'static str {
    match agent {
        Agent::Antigravity => "mremotex",
        _ => "hooks",
    }
}

impl<'j, 'a> Entries<'j, 'a> {
    pub fn find(json: &'j Json<'a>, agent: Agent) -> Result<Self, Refused> {
        let holder = match &json.root {
            Some(root) => only(root, holder(agent))?,
            None => None,
        };
        let events = match holder.map(|(_, holder)| &holder.value) {
            None => &[][..],
            Some(Value::Object(events)) => &events.properties,
            Some(_) => return Err(Refused::UnknownShape),
        };
        let mut entries = Self {
            agent,
            holder,
            events,
            found: Vec::new(),
            missing: events::of(agent).iter().collect(),
        };
        for (index, event) in events.iter().enumerate() {
            let name = event.name.as_str();
            let is_known = events::of(agent).iter().any(|known| known.name == name);
            let is_double = events[..index]
                .iter()
                .any(|other| other.name.as_str() == name);
            match &event.value {
                _ if is_double => return Err(Refused::UnknownShape),
                Value::Array(list) => entries.look(index, name, list, is_known)?,
                _ if is_known => return Err(Refused::UnknownShape),
                // Qwen has more than events there.
                _ => {}
            }
        }
        Ok(entries)
    }

    pub fn state(&self) -> Setup {
        if self.found.is_empty() {
            Setup::NotSetUp
        } else if self.missing.is_empty() && self.found.iter().all(|entry| !entry.is_stale) {
            Setup::SetUp
        } else {
            Setup::NeedsUpdate
        }
    }

    /// Looks through the list of an event. In one that we do not write into, everything goes.
    fn look(
        &mut self,
        event: usize,
        name: &str,
        list: &Array,
        is_strict: bool,
    ) -> Result<(), Refused> {
        for (element, value) in list.elements.iter().enumerate() {
            let hooks = match hooks(self.agent, value) {
                Ok(hooks) => hooks,
                Err(problem) if is_strict => return Err(problem),
                Err(_) => continue,
            };
            for (hook, object) in hooks {
                if is_ours(self.agent, object) {
                    let group = hook.and(value.as_object());
                    let is_stale = !self.take(name, group, object);
                    self.found.push(Entry {
                        event,
                        element,
                        hook,
                        is_stale,
                    });
                }
            }
        }
        Ok(())
    }

    /// Whether the hook is one that was missing until now.
    fn take(&mut self, name: &str, group: Option<&Object>, hook: &Object) -> bool {
        let agent = self.agent;
        let place = self.missing.iter().position(|event| {
            event.name == name
                && is_exact(agent, hook, event)
                && match group {
                    Some(group) => has_matcher(group, event),
                    None => event.matcher.is_none(),
                }
        });
        place.map(|place| self.missing.remove(place)).is_some()
    }
}

/// The hooks of an element of a list, with their numbers if it is a group.
fn hooks<'v, 'a>(
    agent: Agent,
    element: &'v Value<'a>,
) -> Result<Vec<(Option<usize>, &'v Object<'a>)>, Refused> {
    let object = element.as_object().ok_or(Refused::UnknownShape)?;
    let hooks = match only(object, "hooks")?.map(|(_, hooks)| &hooks.value) {
        None if agent == Agent::Antigravity => return Ok(vec![(None, object)]),
        Some(Value::Array(hooks)) => hooks,
        _ => return Err(Refused::UnknownShape),
    };
    let hooks = hooks.elements.iter().enumerate();
    let hooks = hooks.map(|(index, hook)| Some((Some(index), hook.as_object()?)));
    hooks.collect::<Option<_>>().ok_or(Refused::UnknownShape)
}
