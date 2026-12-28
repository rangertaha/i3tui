//! Raises: to a running handler, else an app the directory starts, the
//! raise held until it adds a listener for the intent; results passed
//! back to the raiser and kept a while for a host to ask after.

use std::time::{Duration, Instant};

use super::{Agent, Choice, Effect, InstanceId, Opening, Pick, named, takes};
use crate::directory::{AppRecord, takes_kind};
use crate::protocol::{
    AppIdentifier, AppIntent, AppMetadata, Body, IntentEvent, IntentMetadata, IntentResolutionInfo,
    IntentResultInfo, RaiseIntentRequest, RaiseIntentResponse, RaiseIntentResult,
};
use crate::{Context, ResolveError};

/// The most raises kept, their results with them. Past it the oldest is
/// forgotten.
pub(super) const MOST_RAISES: usize = 256;

/// How long a raise's result is kept for a host to ask after.
const RAISE_KEPT: Duration = Duration::from_secs(600);

/// Where a raise can go.
#[derive(Debug, Clone)]
pub(super) enum Target {
    /// A running instance, handling it as this intent.
    Running(InstanceId, String),
    /// An app the directory starts, handling it as this intent.
    App(AppRecord, String),
}

/// Where a raise stands.
#[derive(Debug, Clone)]
enum State {
    /// Waiting for the host to pick one of these ([`Pick::Hold`]): as
    /// many as took it.
    Choosing(Vec<(Choice, Target)>),
    /// Waiting for app `app`, started for it, until `until`.
    Launching { app: String, until: Instant },
    /// Told to its handler, its result to come.
    Delivered(InstanceId),
    /// Its result came, or it failed.
    Done,
}

/// A raise.
#[derive(Debug, Clone)]
pub(super) struct Raise {
    /// The agent's id for it, the handler's `raiseIntentRequestUuid`.
    id: String,
    /// Who raised it; none for the host, or one gone since.
    from: Option<InstanceId>,
    /// The raiser's request id, its responses' `requestUuid`.
    request: Option<String>,
    intent: String,
    context: Context,
    state: State,
    /// Who took it.
    handler: Option<AppIdentifier>,
    at: Instant,
    result: Option<IntentResultInfo>,
    error: Option<String>,
}

/// How a raise went, when it went anywhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaiseOutcome {
    /// Told to its handler.
    Delivered {
        /// The raise's id.
        id: String,
        /// Who took it.
        handler: AppIdentifier,
        /// The intent it took it as.
        intent: String,
    },
    /// Several take it: held until the host picks one ([`Pick::Hold`]).
    Choosing {
        /// The raise's id.
        id: String,
        /// Those to pick from.
        choices: Vec<Choice>,
    },
    /// Several take it: the raiser is to raise it again naming one
    /// ([`Pick::Ask`]).
    Asked(AppIntent),
    /// The directory's app started for it, the raise held until it adds
    /// a listener for the intent.
    Launching {
        /// The raise's id.
        id: String,
        /// The app.
        app: String,
    },
}

impl Agent {
    /// Raises `r` from instance `raiser` (none for the host), its
    /// request `request`: to the one running handler, else the one
    /// the resolver picks, else an app the directory starts.
    pub(super) fn raise(
        &mut self,
        raiser: Option<InstanceId>,
        request: Option<String>,
        r: RaiseIntentRequest,
        now: Instant,
    ) -> Result<RaiseOutcome, String> {
        super::check_context(&r.context)?;
        let mut targets = self.targets(&r.intent, r.context.kind(), r.app.as_ref())?;
        let at = if targets.len() == 1 {
            0
        } else {
            let choices: Vec<Choice> = targets.iter().map(|(c, _)| c.clone()).collect();
            match self
                .resolver
                .as_ref()
                .map_or(Pick::Ask, |pick| pick(&choices))
            {
                Pick::One(at) if at < targets.len() => at,
                Pick::One(_) => return Err(named(ResolveError::UserCancelled)),
                Pick::Ask => {
                    return Ok(RaiseOutcome::Asked(AppIntent {
                        intent: IntentMetadata {
                            name: r.intent.clone(),
                            display_name: Some(r.intent),
                        },
                        apps: choices.into_iter().map(|c| c.app).collect(),
                    }));
                }
                Pick::Hold => {
                    let id = self.keep(raiser, request, &r, State::Choosing(targets), now);
                    return Ok(RaiseOutcome::Choosing { id, choices });
                }
            }
        };
        let (_, target) = targets.swap_remove(at);
        let id = self.keep(raiser, request, &r, State::Done, now);
        self.go(&id, target, now)
    }

    /// Raises `intent` with `context` as the host, to `app` if named.
    pub fn raise_intent(
        &mut self,
        intent: &str,
        context: Context,
        app: Option<AppIdentifier>,
        now: Instant,
    ) -> Result<(RaiseOutcome, Vec<Effect>), String> {
        let request = RaiseIntentRequest {
            intent: intent.to_owned(),
            context,
            app,
        };
        match self.raise(None, None, request, now) {
            Ok(raised) => Ok((raised, self.drain())),
            Err(why) => {
                self.outbox.clear();
                Err(why)
            }
        }
    }

    /// The host picked choice `pick` for raise `id` held for it, or none
    /// to cancel it with `UserCancelled`.
    pub fn choose(&mut self, id: &str, pick: Option<usize>, now: Instant) -> Vec<Effect> {
        let Some(at) = self.raises.iter().position(|r| r.id == id) else {
            return Vec::new();
        };
        let State::Choosing(targets) = &self.raises[at].state else {
            return Vec::new();
        };
        let target = pick
            .and_then(|pick| targets.get(pick))
            .map(|(_, t)| t.clone());
        self.raises[at].state = State::Done;
        match target {
            Some(target) => {
                if let Err(why) = self.go(id, target, now) {
                    self.fail(id, &why);
                }
            }
            None => self.fail(id, &named(ResolveError::UserCancelled)),
        }
        self.drain()
    }

    /// Where a raise of `intent` with a context of `kind` can go: the
    /// running handlers, else the directory's apps, those `app` names
    /// when it names one.
    fn targets(
        &self,
        intent: &str,
        kind: &str,
        app: Option<&AppIdentifier>,
    ) -> Result<Vec<(Choice, Target)>, String> {
        let wanted = |app_id: &str, instance: Option<InstanceId>| {
            app.is_none_or(|app| {
                app.app_id == app_id
                    && app.instance_id.as_ref().is_none_or(|i| {
                        Some(i.as_str()) == instance.map(|n| n.to_string()).as_deref()
                    })
            })
        };
        let mut ids: Vec<InstanceId> = self.instances.keys().copied().collect();
        ids.sort_unstable();
        let mut found = Vec::new();
        for id in ids {
            let Some(instance) = self.instances.get(&id) else {
                continue;
            };
            if !wanted(&instance.app, Some(id)) {
                continue;
            }
            for listener in instance.intents.iter().filter(|l| takes(l, intent, kind)) {
                let choice = Choice {
                    intent: listener.intent.clone(),
                    app: AppMetadata {
                        app_id: instance.app.clone(),
                        instance_id: Some(id.to_string()),
                        title: self
                            .directory
                            .app(&instance.app)
                            .map(|a| a.title().to_owned()),
                    },
                    running: true,
                };
                found.push((choice, Target::Running(id, listener.intent.clone())));
            }
        }
        if !found.is_empty() {
            return Ok(found);
        }
        if app.is_some_and(|app| app.instance_id.is_some()) {
            return Err("TargetInstanceUnavailable".to_owned());
        }
        for (record, decl) in self.directory.handlers(Some(intent), kind) {
            if !wanted(&record.name, None) {
                continue;
            }
            let choice = Choice {
                intent: decl.name.clone(),
                app: AppMetadata {
                    app_id: record.name.clone(),
                    instance_id: None,
                    title: Some(record.title().to_owned()),
                },
                running: false,
            };
            found.push((choice, Target::App(record.clone(), decl.name.clone())));
        }
        match (found.is_empty(), app) {
            (true, Some(_)) => Err("TargetAppUnavailable".to_owned()),
            (true, None) => Err(named(ResolveError::NoAppsFound)),
            (false, _) => Ok(found),
        }
    }

    /// Keeps a new raise: its id.
    fn keep(
        &mut self,
        raiser: Option<InstanceId>,
        request: Option<String>,
        r: &RaiseIntentRequest,
        state: State,
        now: Instant,
    ) -> String {
        self.forget_old(now);
        let id = self.uuids.next_uuid();
        self.raises.push(Raise {
            id: id.clone(),
            from: raiser,
            request,
            intent: r.intent.clone(),
            context: r.context.clone(),
            state,
            handler: None,
            at: now,
            result: None,
            error: None,
        });
        id
    }

    /// Sends raise `id` to `target`: told to a running handler, or the
    /// app started and the raise held for it.
    fn go(&mut self, id: &str, target: Target, now: Instant) -> Result<RaiseOutcome, String> {
        let at = self
            .raises
            .iter()
            .position(|r| r.id == id)
            .ok_or_else(|| named(ResolveError::IntentDeliveryFailed))?;
        match target {
            Target::Running(handler, intent) => {
                if !self.instances.contains_key(&handler) {
                    self.raises.remove(at);
                    return Err(named(ResolveError::IntentDeliveryFailed));
                }
                self.deliver(at, handler, intent.clone());
                Ok(RaiseOutcome::Delivered {
                    id: id.to_owned(),
                    handler: self.identity(handler),
                    intent,
                })
            }
            Target::App(app, intent) => {
                if app.start.is_none() {
                    self.raises.remove(at);
                    return Err(named(ResolveError::IntentDeliveryFailed));
                }
                let until = now + self.launch_wait;
                self.raises[at].intent.clone_from(&intent);
                self.raises[at].state = State::Launching {
                    app: app.name.clone(),
                    until,
                };
                // One start an app, a raise more waiting on it.
                if self.starting.get(&app.name).is_none_or(|t| *t <= now) {
                    self.starting.insert(app.name.clone(), until);
                    self.outbox.push(Effect::Open {
                        app: app.clone(),
                        intent: Some(intent),
                    });
                }
                Ok(RaiseOutcome::Launching {
                    id: id.to_owned(),
                    app: app.name,
                })
            }
        }
    }

    /// Tells raise `at` to `handler` as `intent`, and its raiser where
    /// it went.
    fn deliver(&mut self, at: usize, handler: InstanceId, intent: String) {
        let source = self.identity(handler);
        let raise = &mut self.raises[at];
        raise.state = State::Delivered(handler);
        raise.intent.clone_from(&intent);
        raise.handler = Some(source.clone());
        let (id, raiser, request, context) = (
            raise.id.clone(),
            raise.from,
            raise.request.clone(),
            raise.context.clone(),
        );
        let originating_app = raiser.map(|r| self.identity(r));
        self.send_event(
            handler,
            Body::IntentEvent(IntentEvent {
                intent: intent.clone(),
                context,
                originating_app,
                raise_intent_request_uuid: id,
            }),
        );
        if let Some(raiser) = raiser {
            let body = Body::RaiseIntentResponse(RaiseIntentResponse {
                intent_resolution: Some(IntentResolutionInfo { source, intent }),
                ..RaiseIntentResponse::default()
            });
            self.send_response(raiser, body, request);
        }
    }

    /// Raises held for an app started for them, of `intent` with a type
    /// `contexts` takes, go to instance `handler`, which now handles it.
    pub(super) fn held_for(
        &mut self,
        handler: InstanceId,
        intent: &str,
        contexts: &[String],
        now: Instant,
    ) {
        let mut started = Vec::new();
        for at in 0..self.raises.len() {
            let raise = &self.raises[at];
            let State::Launching { app, until } = &raise.state else {
                continue;
            };
            if raise.intent != intent
                || *until <= now
                || !crate::directory::takes_kind(contexts, raise.context.kind())
            {
                continue;
            }
            started.push(app.clone());
            self.deliver(at, handler, intent.to_owned());
        }
        for app in started {
            self.starting.remove(&app);
        }
    }

    /// Raise `id`'s result, or why the handler has none, from instance
    /// `from` (none: the host): passed to the raiser. Its intent.
    pub(super) fn result(
        &mut self,
        from: Option<InstanceId>,
        id: &str,
        result: Result<IntentResultInfo, String>,
    ) -> Result<String, String> {
        let raise = self
            .raises
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| format!("no intent raised as {id} (or long ago)"))?;
        let State::Delivered(handler) = raise.state else {
            return Err(if raise.result.is_some() || raise.error.is_some() {
                format!("intent {id} has its result already")
            } else {
                format!("intent {id} has no handler yet")
            });
        };
        if from.is_some_and(|from| from != handler) {
            return Err(format!("intent {id} was raised to another instance"));
        }
        raise.state = State::Done;
        match &result {
            Ok(result) => raise.result = Some(result.clone()),
            Err(why) => raise.error = Some(why.clone()),
        }
        let (raiser, request, intent) = (raise.from, raise.request.clone(), raise.intent.clone());
        if let Some(raiser) = raiser {
            let (intent_result, error) = match result {
                Ok(result) => (Some(result), None),
                Err(why) => (None, Some(why)),
            };
            let body = Body::RaiseIntentResultResponse(RaiseIntentResult {
                intent_result,
                error,
            });
            self.send_response(raiser, body, request);
        }
        Ok(intent)
    }

    /// Raise `id` comes to nothing for `why`: its raiser told, if it was
    /// still waiting to hear where it went.
    fn fail(&mut self, id: &str, why: &str) {
        let Some(raise) = self.raises.iter_mut().find(|r| r.id == id) else {
            return;
        };
        raise.state = State::Done;
        raise.error = Some(why.to_owned());
        let (raiser, request) = (raise.from, raise.request.clone());
        if let Some(raiser) = raiser {
            let body = Body::RaiseIntentResponse(RaiseIntentResponse {
                error: Some(why.to_owned()),
                ..RaiseIntentResponse::default()
            });
            self.send_response(raiser, body, request);
        }
    }

    /// Instance `id` is gone: what it was handling fails, and what it
    /// raised is told to no one.
    pub(super) fn handler_gone(&mut self, id: InstanceId) {
        let mut told = Vec::new();
        for raise in &mut self.raises {
            if raise.from == Some(id) {
                raise.from = None;
            }
            if matches!(raise.state, State::Delivered(h) if h == id) {
                raise.state = State::Done;
                raise.error = Some("IntentHandlerRejected".to_owned());
                if let Some(raiser) = raise.from {
                    told.push((raiser, raise.request.clone()));
                }
            }
        }
        for (raiser, request) in told {
            let body = Body::RaiseIntentResultResponse(RaiseIntentResult {
                intent_result: None,
                error: Some("IntentHandlerRejected".to_owned()),
            });
            self.send_response(raiser, body, request);
        }
    }

    /// What has run out by `now`: a raise held for an app that never
    /// added its listener fails with `IntentDeliveryFailed`, and old
    /// raises, starts and opens are forgotten. A host calls it every
    /// second or so.
    pub fn expire(&mut self, now: Instant) -> Vec<Effect> {
        let late: Vec<String> = self
            .raises
            .iter()
            .filter(|r| matches!(r.state, State::Launching { until, .. } if until <= now))
            .map(|r| r.id.clone())
            .collect();
        for id in late {
            self.fail(&id, &named(ResolveError::IntentDeliveryFailed));
        }
        self.starting.retain(|_, until| *until > now);
        self.opens.retain(|open| open.until > now);
        self.forget_old(now);
        self.drain()
    }

    /// App `app`, started for raises, didn't start: they fail with
    /// `IntentDeliveryFailed`.
    pub fn launch_failed(&mut self, app: &str) -> Vec<Effect> {
        let waiting: Vec<String> = self
            .raises
            .iter()
            .filter(|r| matches!(&r.state, State::Launching { app: a, .. } if a == app))
            .map(|r| r.id.clone())
            .collect();
        for id in waiting {
            self.fail(&id, &named(ResolveError::IntentDeliveryFailed));
        }
        self.starting.remove(app);
        self.opens.retain(|open| open.app != app);
        self.drain()
    }

    /// Opens `app` from the directory, `context` held for its first
    /// listener of that type.
    pub(super) fn open(
        &mut self,
        app: &str,
        context: Option<Context>,
        now: Instant,
    ) -> Result<AppIdentifier, String> {
        let record = self
            .directory
            .app(app)
            .cloned()
            .ok_or_else(|| "AppNotFound".to_owned())?;
        if record.start.is_none() {
            return Err("ErrorOnLaunch".to_owned());
        }
        if let Some(context) = context {
            super::check_context(&context)?;
            self.opens.push(Opening {
                app: app.to_owned(),
                context,
                until: now + self.launch_wait,
            });
        }
        self.outbox.push(Effect::Open {
            app: record,
            intent: None,
        });
        Ok(AppIdentifier {
            app_id: app.to_owned(),
            instance_id: None,
        })
    }

    /// The apps `intent` would go to with `context` (whatever contexts they
    /// take, when none): those running, then the directory's.
    pub(super) fn find_intent(
        &self,
        intent: &str,
        context: Option<&Context>,
    ) -> Result<AppIntent, String> {
        let takes = |name: &str, contexts: &[String]| {
            name == intent && context.is_none_or(|context| takes_kind(contexts, context.kind()))
        };
        let mut ids: Vec<InstanceId> = self.instances.keys().copied().collect();
        ids.sort_unstable();
        let mut apps = Vec::new();
        for id in ids {
            let Some(instance) = self.instances.get(&id) else {
                continue;
            };
            let listeners = instance.intents.iter();
            for _ in listeners.filter(|l| takes(&l.intent, &l.contexts)) {
                apps.push(AppMetadata {
                    app_id: instance.app.clone(),
                    instance_id: Some(id.to_string()),
                    title: self
                        .directory
                        .app(&instance.app)
                        .map(|a| a.title().to_owned()),
                });
            }
        }
        for record in &self.directory.apps {
            let decls = record.intents.iter();
            for _ in decls.filter(|d| takes(&d.name, &d.contexts)) {
                apps.push(AppMetadata {
                    app_id: record.name.clone(),
                    instance_id: None,
                    title: Some(record.title().to_owned()),
                });
            }
        }
        if apps.is_empty() {
            return Err(named(ResolveError::NoAppsFound));
        }
        Ok(AppIntent {
            intent: IntentMetadata {
                name: intent.to_owned(),
                display_name: Some(intent.to_owned()),
            },
            apps,
        })
    }

    /// Raise `id` as it stands, as JSON: its intent, its handler, and its
    /// result once it came.
    #[must_use]
    pub fn raised(&self, id: &str) -> Option<serde_json::Value> {
        let raise = self.raises.iter().find(|r| r.id == id)?;
        let launching = match &raise.state {
            State::Launching { app, .. } => Some(app.clone()),
            _ => None,
        };
        let done = raise.result.is_some() || raise.error.is_some();
        Some(serde_json::json!({
            "id": raise.id,
            "intent": raise.intent,
            "context": raise.context,
            "handler": raise.handler,
            "choosing": matches!(raise.state, State::Choosing(_)),
            "launching": launching,
            "result": raise.result,
            "done": done,
            "error": raise.error,
        }))
    }

    /// Forgets raises older than [`RAISE_KEPT`], and the oldest past
    /// [`MOST_RAISES`], leaving room for one more.
    fn forget_old(&mut self, now: Instant) {
        self.raises.retain(|r| {
            now.duration_since(r.at) < RAISE_KEPT
                || matches!(r.state, State::Launching { .. } | State::Choosing(_))
        });
        while self.raises.len() >= MOST_RAISES {
            self.raises.remove(0);
        }
    }
}
