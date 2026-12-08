//! The one seam between balaur and a model. Everything balaur keeps (the session log, tool
//! definitions, messages) is in the Anthropic Messages shape, because that is the first
//! provider; another provider translates to and from it inside its own module.

use serde_json::Value;

pub struct Request<'a> {
    /// Frozen for the whole session, so the prompt cache keeps working.
    pub system: &'a str,
    /// Tool definitions as sent at the session's start: `{name, description, input_schema}`.
    /// Tools added later travel as `tool_addition` system messages inside `messages`.
    pub tools: &'a [Value],
    pub messages: &'a [Value],
}

/// What the person sees while a reply streams in.
pub enum Event<'a> {
    Text(&'a str),
    Thinking(&'a str),
}

pub struct Reply {
    /// Every content block exactly as the model sent it (thinking blocks included):
    /// it goes back unchanged in the next request.
    pub content: Vec<Value>,
    pub stop_reason: String,
    /// tool_use ids whose input arrived as invalid JSON (eager input streaming).
    pub invalid_input: Vec<(String, String)>,
}

pub trait Provider {
    fn send(&self, req: &Request, on: &mut dyn FnMut(Event)) -> Result<Reply, String>;
}
