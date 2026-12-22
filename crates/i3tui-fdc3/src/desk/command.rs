//! The agent's `fdc3.*` methods, a JSON object of params each, as a
//! host's own command line or control socket names them (imux's
//! `imux fdc3`): channels, joining, broadcasting, intents, raises and
//! their results. An instance is named by `instance`, the host's number.

use std::time::Instant;

use i3tui_core::config::{ChannelDef, Rgb, channel_colour};
use serde_json::{Value, json};

use super::{Agent, ChannelChange, Effect, InstanceId, RaiseOutcome};
use crate::Context;
use crate::protocol::{AddIntentListenerRequest, AppIdentifier, IntentResultInfo};

/// The grey a channel added with no colour is.
const GREY: Rgb = Rgb(0x88, 0x88, 0x88);

/// `params[key]` as text, when it's given.
fn text(params: &Value, key: &str) -> Result<Option<String>, String> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(_) => Err(format!("\"{key}\" is text")),
    }
}

/// `params[key]` as text, which the method needs.
fn needed(params: &Value, method: &str, key: &str) -> Result<String, String> {
    text(params, key)?.ok_or_else(|| format!("{method} needs \"{key}\""))
}

/// `params[key]`, an instance's number, when it's given.
fn instance_in(params: &Value, key: &str) -> Result<Option<InstanceId>, String> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(n) => n
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("\"{key}\" is an instance's number")),
    }
}

/// `params[key]` as words: a list of text, or one.
fn words(params: &Value, key: &str) -> Result<Vec<String>, String> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(one)) => Ok(vec![one.clone()]),
        Some(Value::Array(list)) => list
            .iter()
            .map(|w| w.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| format!("\"{key}\" is a list of text")),
        Some(_) => Err(format!("\"{key}\" is a list of text")),
    }
}

/// `params.context`, a context.
fn context_in(params: &Value, method: &str) -> Result<Context, String> {
    let json = params
        .get("context")
        .cloned()
        .ok_or_else(|| format!("{method} needs \"context\""))?;
    Context::from_json(json).map_err(|error| error.to_string())
}

/// A result as given: a context, `{"context": ...}` or `{"channel":
/// ...}`, or null for none.
fn result_in(value: Option<&Value>) -> Result<IntentResultInfo, String> {
    match value {
        None | Some(Value::Null) => Ok(IntentResultInfo::default()),
        Some(value) if value.get("type").is_some() => Ok(IntentResultInfo {
            context: Some(Context::from_json(value.clone()).map_err(|e| e.to_string())?),
            channel: None,
        }),
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|_| "a result is a context, or null".to_owned()),
    }
}

impl Agent {
    /// Answers method `method` with `params`: what it says back, or why
    /// it failed, with what to send and start.
    pub fn command(
        &mut self,
        method: &str,
        params: &Value,
        now: Instant,
    ) -> (Result<Value, String>, Vec<Effect>) {
        let answer = self.answer(method, params, now);
        if answer.is_err() {
            self.outbox.clear();
        }
        (answer, self.drain())
    }

    /// [`Agent::command`]'s answer.
    fn answer(&mut self, method: &str, params: &Value, now: Instant) -> Result<Value, String> {
        let instance = || {
            instance_in(params, "instance")?.ok_or_else(|| format!("{method} needs \"instance\""))
        };
        match method {
            "fdc3.channels" => Ok(self.channels_json()),
            "fdc3.join" | "fdc3.leave" => {
                let id = instance()?;
                let channel = match method {
                    "fdc3.join" => Some(needed(params, method, "channel")?),
                    _ => None,
                };
                let effects = self.set_channel(id, channel.as_deref())?;
                self.outbox.extend(effects);
                Ok(json!({ "instance": id, "channel": self.channel_of(id) }))
            }
            "fdc3.current" => {
                let id = instance()?;
                Ok(json!({ "instance": id, "channel": self.channel_of(id) }))
            }
            "fdc3.broadcast" => {
                let context = context_in(params, method)?;
                let kind = context.kind().to_owned();
                let from = instance_in(params, "instance")?;
                let channel = self.channel_in(params, from)?;
                let told = self.send_broadcast(from, &channel, &context)?;
                Ok(json!({ "channel": channel, "type": kind, "told": told }))
            }
            "fdc3.context" => {
                let channel = self.channel_in(params, instance_in(params, "instance")?)?;
                let kind = text(params, "type")?;
                let context = self.current_context(&channel, kind.as_deref());
                Ok(json!({ "channel": channel, "context": context }))
            }
            "fdc3.channel.add" | "fdc3.channel.edit" | "fdc3.channel.remove" => {
                let effects = self.change_channels(change_in(method, params)?)?;
                self.outbox.extend(effects);
                Ok(self.channels_json())
            }
            "fdc3.channel.load" => {
                let (taken, effects) = self.load_channels(kept_in(params)?);
                self.outbox.extend(effects);
                Ok(json!({ "taken": taken }))
            }
            "fdc3.channel.reset" => {
                let effects = self.reset_channels();
                self.outbox.extend(effects);
                Ok(self.channels_json())
            }
            _ => self.answer_intents(method, params, now),
        }
    }

    /// The intents' methods.
    fn answer_intents(
        &mut self,
        method: &str,
        params: &Value,
        now: Instant,
    ) -> Result<Value, String> {
        let instance = || {
            instance_in(params, "instance")?.ok_or_else(|| format!("{method} needs \"instance\""))
        };
        match method {
            "fdc3.intent.add" => {
                let id = instance()?;
                let intent = needed(params, method, "intent")?;
                let contexts = words(params, "contexts")?;
                let request = AddIntentListenerRequest {
                    intent: intent.clone(),
                    context_types: Some(contexts),
                };
                let listener = self.add_intent_listener(id, request, now)?;
                Ok(json!({ "instance": id, "intent": intent, "listener": listener }))
            }
            "fdc3.intent.remove" => {
                let id = instance()?;
                let intent = text(params, "intent")?;
                let removed = self.remove_intents(id, intent.as_deref());
                Ok(json!({ "instance": id, "removed": removed }))
            }
            "fdc3.intents" => {
                let intent = text(params, "intent")?;
                let kind = text(params, "type")?;
                Ok(self.intents_json(intent.as_deref(), kind.as_deref()))
            }
            "fdc3.raise" => self.command_raise(params, now),
            "fdc3.result" => {
                let id = needed(params, method, "id")?;
                let result = match text(params, "error")? {
                    Some(why) => Err(why),
                    None => Ok(result_in(params.get("result"))?),
                };
                let intent = self.result(instance_in(params, "instance")?, &id, result)?;
                Ok(json!({ "id": id, "intent": intent }))
            }
            "fdc3.raised" => {
                let id = needed(params, method, "id")?;
                self.raised(&id)
                    .ok_or_else(|| format!("no intent raised as {id} (or long ago)"))
            }
            other => Err(format!("no method {other}")),
        }
    }

    /// `fdc3.raise`: from `instance` if named, to `target_instance` or
    /// `target_app` if named.
    fn command_raise(&mut self, params: &Value, now: Instant) -> Result<Value, String> {
        let intent = needed(params, "fdc3.raise", "intent")?;
        let context = context_in(params, "fdc3.raise")?;
        let raiser = instance_in(params, "instance")?;
        let app = match (
            instance_in(params, "target_instance")?,
            text(params, "target_app")?,
        ) {
            (Some(id), _) => Some(AppIdentifier {
                instance_id: Some(id.to_string()),
                ..self.identity(id)
            }),
            (None, Some(app)) => Some(AppIdentifier {
                app_id: app,
                instance_id: None,
            }),
            (None, None) => None,
        };
        let request = crate::protocol::RaiseIntentRequest {
            intent: intent.clone(),
            context,
            app,
        };
        Ok(match self.raise(raiser, None, request, now)? {
            RaiseOutcome::Delivered {
                id,
                handler,
                intent,
            } => {
                json!({ "id": id, "intent": intent, "handler": handler })
            }
            RaiseOutcome::Choosing { id, choices } => {
                let apps: Vec<_> = choices.into_iter().map(|c| c.app).collect();
                json!({ "id": id, "intent": intent, "handler": null, "choosing": apps })
            }
            RaiseOutcome::Asked(app_intent) => {
                json!({ "id": null, "intent": intent, "handler": null, "choose": app_intent })
            }
            RaiseOutcome::Launching { id, app } => {
                json!({ "id": id, "intent": intent, "handler": null, "launching": app })
            }
        })
    }

    /// The channel a call names, else the one instance `from` is on.
    fn channel_in(&self, params: &Value, from: Option<InstanceId>) -> Result<String, String> {
        if let Some(channel) = text(params, "channel")? {
            return Ok(self.channel_key(&channel).0);
        }
        let from = from.ok_or("name a \"channel\" or an \"instance\" on one")?;
        self.channel_of(from)
            .map(str::to_owned)
            .ok_or_else(|| format!("instance {from} is on no channel"))
    }

    /// Instance `id` no longer handles `intent` (any, when `None`): how
    /// many listeners went.
    pub fn remove_intents(&mut self, id: InstanceId, intent: Option<&str>) -> usize {
        let Some(instance) = self.instances.get_mut(&id) else {
            return 0;
        };
        let before = instance.intents.len();
        instance
            .intents
            .retain(|l| intent.is_some_and(|intent| l.intent != intent));
        before - instance.intents.len()
    }

    /// The user channels, each with the instances on it and the type of
    /// the newest context on it.
    #[must_use]
    pub fn channels_json(&self) -> Value {
        let channels: Vec<Value> = self
            .channels
            .iter()
            .map(|channel| {
                let mut on: Vec<InstanceId> = self
                    .instances
                    .iter()
                    .filter(|(_, i)| i.channel.as_deref() == Some(channel.id.as_str()))
                    .map(|(id, _)| *id)
                    .collect();
                on.sort_unstable();
                let Rgb(red, green, blue) = channel.colour;
                let last = self.contexts.newest(&channel.id, "*");
                json!({
                    "id": channel.id,
                    "name": channel.name,
                    "colour": format!("#{red:02x}{green:02x}{blue:02x}"),
                    "description": channel.description,
                    "instances": on,
                    "last": last.as_ref().map(Context::kind),
                })
            })
            .collect();
        json!({ "channels": channels })
    }

    /// The intent handlers running, of `intent` and for `kind` if named,
    /// and the intents a context of `kind` can be raised with.
    #[must_use]
    pub fn intents_json(&self, intent: Option<&str>, kind: Option<&str>) -> Value {
        let mut ids: Vec<InstanceId> = self.instances.keys().copied().collect();
        ids.sort_unstable();
        let mut handlers = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for id in ids {
            let Some(instance) = self.instances.get(&id) else {
                continue;
            };
            for listener in &instance.intents {
                let takes_kind =
                    kind.is_none_or(|kind| crate::directory::takes_kind(&listener.contexts, kind));
                if intent.is_some_and(|i| i != listener.intent) || !takes_kind {
                    continue;
                }
                names.push(listener.intent.clone());
                handlers.push(json!({
                    "instance": id,
                    "app": instance.app,
                    "intent": listener.intent,
                    "contexts": listener.contexts,
                }));
            }
        }
        names.sort();
        names.dedup();
        let intents = kind.map(|_| names);
        json!({ "handlers": handlers, "intents": intents })
    }
}

/// The change an `fdc3.channel.*` method asks for.
fn change_in(method: &str, params: &Value) -> Result<ChannelChange, String> {
    let colour = || {
        text(params, "colour")?
            .map(|colour| channel_colour(colour.trim()))
            .transpose()
    };
    let channel = needed(params, method, "channel")?;
    Ok(match method {
        "fdc3.channel.add" => ChannelChange::Add(ChannelDef {
            id: channel.trim().to_owned(),
            name: text(params, "name")?.unwrap_or_default().trim().to_owned(),
            colour: colour()?.unwrap_or(GREY),
            description: text(params, "description")?.unwrap_or_default(),
        }),
        "fdc3.channel.edit" => ChannelChange::Edit {
            id: channel,
            name: text(params, "name")?.map(|name| name.trim().to_owned()),
            colour: colour()?,
            description: text(params, "description")?,
        },
        _ => ChannelChange::Remove(channel),
    })
}

/// The channels `fdc3.channel.load` gives.
fn kept_in(params: &Value) -> Result<Vec<ChannelDef>, String> {
    let list = params["channels"]
        .as_array()
        .ok_or("fdc3.channel.load needs \"channels\", a list")?;
    Ok(list
        .iter()
        .map(|channel| {
            let text = |key: &str| channel[key].as_str().unwrap_or_default().to_owned();
            ChannelDef {
                id: text("id"),
                name: text("name"),
                colour: channel_colour(&text("colour")).unwrap_or(GREY),
                description: text("description"),
            }
        })
        .collect())
}
