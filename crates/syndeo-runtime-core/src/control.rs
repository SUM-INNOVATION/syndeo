//! Who may drive a session.
//!
//! One state machine per session. It answers three questions, always under
//! the session's lock:
//!
//! 1. **May this caller send input now?** Only the current holder, carrying
//!    the current [`Epoch`]. Every transition increases the epoch, so a command
//!    queued, delayed or retried under an earlier owner is refused at the
//!    moment it would execute ([`Control::check_input`]).
//! 2. **May this caller observe the page now?** People with the scope always;
//!    agents and applications only while agent observation is allowed and the
//!    session is not in private mode ([`Control::check_observe`]). An
//!    observation that was in flight across a transition is not delivered to
//!    an agent or application ([`Control::deliver`]).
//! 3. **Is this change of owner legal?** [`Control::apply`]. Each accepted
//!    change returns the [`Effects`] the server must carry out (cancel
//!    in-flight work, close agent media, drop buffered frames) **before** it
//!    acknowledges the change: that is the revocation barrier.
//!
//! The rules that matter most:
//! - A person can always take control, from any live state, without an epoch.
//! - Nothing gives an agent control after a person was involved except that
//!   person's explicit offer, accepted by the agent at the epoch it verified.
//! - A dropped connection never hands control to anyone. A crash or restore
//!   always lands in [`Phase::Paused`] with no holder.
//! - Leaving private mode does not restore agent observation; a person has to
//!   allow it explicitly.
//!
//! What this cannot do: recall what was already delivered. An action that
//! reached the website before a transition happened; only its result report
//! can be withheld or marked `outcome_unknown`.

use crate::error::{ApiError, ErrorCode};
use crate::ids::{ActorId, Epoch};
use serde::{Deserialize, Serialize};

/// Who is asking. Applications act for themselves (assigning work, pausing,
/// completing); agents and people are actors behind an application.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum Caller {
    Application,
    Agent(ActorId),
    Human(ActorId),
    /// The runtime itself (crash recovery, connection loss). Never reachable
    /// from the API.
    System,
}

impl Caller {
    pub fn is_human(&self) -> bool {
        matches!(self, Caller::Human(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Nobody may send input. The state after creation, crash or restore.
    Paused,
    AgentControlled,
    /// An agent or the application asked for a person. The agent's input
    /// authority ended at this transition.
    HumanInterventionRequested,
    /// A person has acknowledged the request and has not yet taken control.
    WaitingForHuman,
    HumanControlled,
    /// A person offered control back to a named agent. Nobody holds input;
    /// the agent may observe to verify the page, then accept at that epoch.
    ResumeRequested,
    /// The holder's connection dropped. Nobody else gains control by it.
    Disconnected,
    Completed,
    Failed,
    Terminated,
}

impl Phase {
    pub fn is_terminal(self) -> bool {
        matches!(self, Phase::Completed | Phase::Failed | Phase::Terminated)
    }

    pub const ALL: [Phase; 10] = [
        Phase::Paused,
        Phase::AgentControlled,
        Phase::HumanInterventionRequested,
        Phase::WaitingForHuman,
        Phase::HumanControlled,
        Phase::ResumeRequested,
        Phase::Disconnected,
        Phase::Completed,
        Phase::Failed,
        Phase::Terminated,
    ];
}

/// A requested change of control.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    /// The application gives a paused, never-intervened session to an agent.
    AssignAgent {
        agent: ActorId,
    },
    /// The holding agent, or the application, asks for a person.
    RequestIntervention,
    /// A person has seen the request.
    AcknowledgeIntervention,
    /// A person takes control, from any live state.
    TakeControl {
        private: bool,
    },
    EnterPrivate,
    ExitPrivate,
    /// A person allows agents to observe again after private mode.
    AllowAgentObservation,
    /// A person offers control back to one agent.
    OfferToAgent {
        agent: ActorId,
    },
    WithdrawOffer,
    /// The offered agent accepts, at the epoch it verified the page at.
    AcceptOffer,
    /// The holder gives control up; nobody holds it afterwards.
    Release,
    /// The application or the holding agent stops agent work. Never over a
    /// person.
    Pause,
    /// The runtime saw the holder's connection drop.
    ConnectionLost {
        actor: ActorId,
    },
    /// The disconnected holder came back.
    Reconnect,
    /// The runtime recovered the browser after a crash, or restored the
    /// session.
    Recovered,
    Complete,
    Fail,
    Terminate,
}

/// What the server must do before acknowledging a transition.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Effects {
    /// Refuse and cancel every operation admitted before this epoch.
    pub fence_before: Option<Epoch>,
    /// Close agent and application media subscriptions, drop their buffered
    /// frames, and withhold any observation still in flight to them.
    pub revoke_agent_observation: bool,
    /// Disable clipboard forwarding, recording and verbose telemetry for the
    /// session (private mode).
    pub private_mode: Option<bool>,
}

/// A change that happened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub from: Phase,
    pub to: Phase,
    pub epoch: Epoch,
    pub by: Caller,
    pub command: Command,
    pub effects: Effects,
}

/// A session's control state. Serialized as part of the session's durable
/// state; see [`Control::recover`] for what happens when it is read back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Control {
    phase: Phase,
    epoch: Epoch,
    holder: Option<Caller>,
    /// Who held control when the connection dropped (`Disconnected` only).
    disconnected_holder: Option<Caller>,
    /// The agent a person offered control to (`ResumeRequested` only).
    offered_to: Option<ActorId>,
    offered_by: Option<ActorId>,
    private: bool,
    agent_observation: bool,
    /// A person has been involved since an agent last held control, so only
    /// a person may give control to an agent.
    human_involved: bool,
}

/// The view of control state the API reports.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlView {
    pub phase: Phase,
    pub epoch: Epoch,
    pub holder: Option<Caller>,
    pub offered_to: Option<ActorId>,
    pub private: bool,
    pub agent_observation: bool,
}

impl Default for Control {
    fn default() -> Self {
        Self::new()
    }
}

fn conflict(message: impl Into<String>) -> ApiError {
    ApiError::new(ErrorCode::ControlConflict, message)
}

impl Control {
    pub fn new() -> Self {
        Control {
            phase: Phase::Paused,
            epoch: Epoch(1),
            holder: None,
            disconnected_holder: None,
            offered_to: None,
            offered_by: None,
            private: false,
            agent_observation: true,
            human_involved: false,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn epoch(&self) -> Epoch {
        self.epoch
    }

    pub fn holder(&self) -> Option<&Caller> {
        self.holder.as_ref()
    }

    pub fn is_private(&self) -> bool {
        self.private
    }

    pub fn agent_observation(&self) -> bool {
        self.agent_observation
    }

    pub fn view(&self) -> ControlView {
        ControlView {
            phase: self.phase,
            epoch: self.epoch,
            holder: self.holder.clone(),
            offered_to: self.offered_to.clone(),
            private: self.private,
            agent_observation: self.agent_observation,
        }
    }

    /// Read back persisted state after a crash or restart. Whatever was
    /// recorded, nobody holds control afterwards and the session is paused;
    /// private mode's revocation of agent observation is kept.
    pub fn recover(mut self) -> Self {
        if !self.phase.is_terminal() {
            let _ = self.apply(&Caller::System, Command::Recovered, None);
        }
        self
    }

    /// May `caller` send input carrying `epoch`?
    pub fn check_input(&self, caller: &Caller, epoch: Epoch) -> Result<(), ApiError> {
        if epoch < self.epoch {
            return Err(ApiError::new(
                ErrorCode::StaleEpoch,
                "control changed since this command was issued",
            )
            .with_detail(serde_json::json!({ "current_epoch": self.epoch })));
        }
        if epoch > self.epoch {
            return Err(ApiError::new(
                ErrorCode::InvalidRequest,
                "the epoch is ahead of the session's",
            ));
        }
        let holds = matches!(self.phase, Phase::AgentControlled | Phase::HumanControlled)
            && self.holder.as_ref() == Some(caller);
        if !holds {
            return Err(ApiError::new(
                ErrorCode::NotController,
                format!("input is not yours in the {:?} state", self.phase),
            )
            .with_detail(serde_json::json!({ "phase": self.phase, "current_epoch": self.epoch })));
        }
        Ok(())
    }

    /// May `caller` observe page content now?
    pub fn check_observe(&self, caller: &Caller) -> Result<(), ApiError> {
        match caller {
            Caller::Human(_) | Caller::System => Ok(()),
            Caller::Agent(_) | Caller::Application => {
                if self.phase.is_terminal() {
                    Err(conflict("the session has ended"))
                } else if self.private || !self.agent_observation {
                    Err(ApiError::new(
                        ErrorCode::ObservationRevoked,
                        if self.private {
                            "a person is in private mode"
                        } else {
                            "observation has not been allowed again since private mode"
                        },
                    ))
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Start an observation: returns the epoch to hand back to
    /// [`Control::deliver`] when the result is ready.
    pub fn observation_ticket(&self, caller: &Caller) -> Result<Epoch, ApiError> {
        self.check_observe(caller)?;
        Ok(self.epoch)
    }

    /// May an observation started at `ticket` be delivered to `caller` now?
    /// For agents and applications, only if nothing changed in between: an
    /// observation that straddles a transition (above all, entry into private
    /// mode) is withheld.
    pub fn deliver(&self, caller: &Caller, ticket: Epoch) -> Result<(), ApiError> {
        self.check_observe(caller)?;
        if !caller.is_human() && ticket != self.epoch {
            return Err(ApiError::new(
                ErrorCode::ObservationRevoked,
                "control changed while this observation ran; it was withheld",
            )
            .with_detail(serde_json::json!({ "current_epoch": self.epoch })));
        }
        Ok(())
    }

    /// Apply `command` from `caller`. `expected` is the epoch the caller
    /// acted on; it is required where the caller's decision depends on the
    /// page state (accepting an offer) and ignored for a person taking over.
    pub fn apply(
        &mut self,
        caller: &Caller,
        command: Command,
        expected: Option<Epoch>,
    ) -> Result<Transition, ApiError> {
        let from = self.phase;
        if from.is_terminal() && !(command == Command::Terminate && from != Phase::Terminated) {
            return Err(conflict("the session has ended"));
        }
        let mut effects = Effects::default();
        let mut next = self.clone();

        match (&command, caller) {
            (Command::AssignAgent { agent }, Caller::Application) => {
                if from != Phase::Paused {
                    return Err(conflict("control can be assigned only while paused"));
                }
                if self.human_involved {
                    return Err(conflict(
                        "a person has been involved; only a person may hand control to an agent",
                    ));
                }
                next.phase = Phase::AgentControlled;
                next.holder = Some(Caller::Agent(agent.clone()));
            }

            (Command::RequestIntervention, Caller::Agent(_) | Caller::Application) => {
                let allowed = match from {
                    Phase::AgentControlled => {
                        caller == &Caller::Application || self.holder.as_ref() == Some(caller)
                    }
                    Phase::Paused => caller == &Caller::Application,
                    _ => false,
                };
                if !allowed {
                    return Err(conflict(
                        "only the controlling agent or the application may ask for a person here",
                    ));
                }
                next.phase = Phase::HumanInterventionRequested;
                next.holder = None;
                next.human_involved = true;
            }

            (Command::AcknowledgeIntervention, Caller::Human(_)) => {
                if from != Phase::HumanInterventionRequested {
                    return Err(conflict("no intervention is pending"));
                }
                next.phase = Phase::WaitingForHuman;
            }

            (Command::TakeControl { private }, Caller::Human(_)) => {
                match (&self.phase, &self.holder) {
                    (Phase::HumanControlled, Some(h)) if h == caller => {
                        if *private && !self.private {
                            return self.apply(caller, Command::EnterPrivate, None);
                        }
                        // Already the holder: nothing changes, no new epoch.
                        return Ok(Transition {
                            from,
                            to: from,
                            epoch: self.epoch,
                            by: caller.clone(),
                            command,
                            effects,
                        });
                    }
                    (Phase::HumanControlled, Some(_)) => {
                        return Err(conflict("another person holds control"));
                    }
                    _ => {}
                }
                // A person taking over a disconnected person keeps that
                // person's private mode on.
                let keep_private = from == Phase::Disconnected && self.private;
                next.phase = Phase::HumanControlled;
                next.holder = Some(caller.clone());
                next.disconnected_holder = None;
                next.offered_to = None;
                next.offered_by = None;
                next.human_involved = true;
                next.private = *private || keep_private;
                if next.private {
                    next.agent_observation = false;
                }
            }

            (Command::EnterPrivate, Caller::Human(_)) => {
                self.require_holder(caller, Phase::HumanControlled)?;
                if self.private {
                    return Err(conflict("already in private mode"));
                }
                next.private = true;
                next.agent_observation = false;
            }

            (Command::ExitPrivate, Caller::Human(_)) => {
                self.require_holder(caller, Phase::HumanControlled)?;
                if !self.private {
                    return Err(conflict("not in private mode"));
                }
                next.private = false;
                // Agent observation stays revoked until allowed explicitly.
            }

            (Command::AllowAgentObservation, Caller::Human(_)) => {
                self.require_holder(caller, Phase::HumanControlled)?;
                if self.private {
                    return Err(conflict("leave private mode first"));
                }
                next.agent_observation = true;
            }

            (Command::OfferToAgent { agent }, Caller::Human(id)) => {
                self.require_holder(caller, Phase::HumanControlled)?;
                if self.private {
                    return Err(conflict("leave private mode before offering control"));
                }
                next.phase = Phase::ResumeRequested;
                next.holder = None;
                next.offered_to = Some(agent.clone());
                next.offered_by = Some(id.clone());
                // The offer is the explicit permission for that agent to look
                // at the page and verify it before accepting.
                next.agent_observation = true;
            }

            (Command::WithdrawOffer, Caller::Human(_)) => {
                if from != Phase::ResumeRequested {
                    return Err(conflict("there is no offer to withdraw"));
                }
                next.phase = Phase::HumanControlled;
                next.holder = Some(caller.clone());
                next.offered_to = None;
                next.offered_by = None;
            }

            (Command::AcceptOffer, Caller::Agent(id)) => {
                if from != Phase::ResumeRequested || self.offered_to.as_ref() != Some(id) {
                    return Err(conflict("there is no offer to this agent"));
                }
                match expected {
                    Some(e) if e == self.epoch => {}
                    Some(_) => {
                        return Err(ApiError::new(
                            ErrorCode::StaleEpoch,
                            "the session changed after you verified it; verify again",
                        )
                        .with_detail(serde_json::json!({ "current_epoch": self.epoch })))
                    }
                    None => {
                        return Err(ApiError::new(
                            ErrorCode::InvalidRequest,
                            "accepting control needs the epoch the page was verified at",
                        ))
                    }
                }
                next.phase = Phase::AgentControlled;
                next.holder = Some(caller.clone());
                next.offered_to = None;
                next.offered_by = None;
                next.human_involved = false;
            }

            (Command::Release, Caller::Agent(_) | Caller::Human(_)) => {
                if !matches!(from, Phase::AgentControlled | Phase::HumanControlled)
                    || self.holder.as_ref() != Some(caller)
                {
                    return Err(ApiError::new(
                        ErrorCode::NotController,
                        "you do not hold control",
                    ));
                }
                next.phase = Phase::Paused;
                next.holder = None;
                next.private = false;
            }

            (Command::Pause, Caller::Application | Caller::Agent(_)) => {
                let allowed = match from {
                    Phase::Paused => {
                        return Ok(Transition {
                            from,
                            to: from,
                            epoch: self.epoch,
                            by: caller.clone(),
                            command,
                            effects,
                        })
                    }
                    Phase::AgentControlled => {
                        caller == &Caller::Application || self.holder.as_ref() == Some(caller)
                    }
                    Phase::HumanInterventionRequested
                    | Phase::WaitingForHuman
                    | Phase::ResumeRequested => caller == &Caller::Application,
                    Phase::Disconnected => {
                        caller == &Caller::Application
                            && matches!(self.disconnected_holder, Some(Caller::Agent(_)))
                    }
                    _ => false,
                };
                if !allowed {
                    return Err(conflict("pausing cannot take control from a person"));
                }
                next.phase = Phase::Paused;
                next.holder = None;
                next.disconnected_holder = None;
                next.offered_to = None;
                next.offered_by = None;
            }

            (Command::ConnectionLost { actor }, Caller::System) => {
                let held = match &self.holder {
                    Some(Caller::Agent(a)) | Some(Caller::Human(a)) => a == actor,
                    _ => false,
                };
                if !held {
                    // Not the holder: connection state is not ownership.
                    return Ok(Transition {
                        from,
                        to: from,
                        epoch: self.epoch,
                        by: caller.clone(),
                        command,
                        effects,
                    });
                }
                next.phase = Phase::Disconnected;
                next.disconnected_holder = self.holder.clone();
                next.holder = None;
            }

            (Command::Reconnect, Caller::Agent(_) | Caller::Human(_)) => {
                if from != Phase::Disconnected || self.disconnected_holder.as_ref() != Some(caller)
                {
                    return Err(conflict("you were not the holder that disconnected"));
                }
                next.phase = if caller.is_human() {
                    Phase::HumanControlled
                } else {
                    Phase::AgentControlled
                };
                next.holder = Some(caller.clone());
                next.disconnected_holder = None;
            }

            (Command::Recovered, Caller::System) => {
                next.phase = Phase::Paused;
                next.holder = None;
                next.disconnected_holder = None;
                next.offered_to = None;
                next.offered_by = None;
                if self.private {
                    next.agent_observation = false;
                }
                next.private = false;
            }

            (Command::Complete, Caller::Application) => {
                if matches!(self.holder, Some(Caller::Human(_)))
                    || matches!(self.disconnected_holder, Some(Caller::Human(_)))
                {
                    return Err(conflict(
                        "a person holds control; the task cannot be completed over them",
                    ));
                }
                next.end(Phase::Completed);
            }

            (Command::Fail, Caller::System) => next.end(Phase::Failed),

            (Command::Terminate, Caller::Application | Caller::System) => {
                next.end(Phase::Terminated)
            }

            _ => {
                return Err(ApiError::new(
                    ErrorCode::Forbidden,
                    format!("{caller:?} may not {command:?}"),
                ))
            }
        }

        next.epoch = self.epoch.next();
        effects.fence_before = Some(next.epoch);
        effects.revoke_agent_observation = self.agent_observation && !next.agent_observation
            || (self.private != next.private && next.private);
        if self.private != next.private {
            effects.private_mode = Some(next.private);
        }
        *self = next;
        debug_assert!(self.invariants_hold(), "{self:?}");
        Ok(Transition {
            from,
            to: self.phase,
            epoch: self.epoch,
            by: caller.clone(),
            command,
            effects,
        })
    }

    /// Enter a terminal phase: nobody holds, is offered, or is waiting to
    /// reconnect. Private mode's revocation of agent observation is kept.
    fn end(&mut self, phase: Phase) {
        self.phase = phase;
        self.holder = None;
        self.disconnected_holder = None;
        self.offered_to = None;
        self.offered_by = None;
        if self.private {
            self.agent_observation = false;
        }
        self.private = false;
    }

    fn require_holder(&self, caller: &Caller, phase: Phase) -> Result<(), ApiError> {
        if self.phase == phase && self.holder.as_ref() == Some(caller) {
            Ok(())
        } else {
            Err(ApiError::new(
                ErrorCode::NotController,
                "only the person holding control may do this",
            ))
        }
    }

    /// The invariants every reachable state satisfies.
    pub fn invariants_hold(&self) -> bool {
        let holder_ok = match self.phase {
            Phase::AgentControlled => matches!(self.holder, Some(Caller::Agent(_))),
            Phase::HumanControlled => matches!(self.holder, Some(Caller::Human(_))),
            _ => self.holder.is_none(),
        };
        // Private mode belongs to a person: one holding control, or one whose
        // connection dropped while holding it.
        let private_ok = !self.private
            || !self.agent_observation
                && (self.phase == Phase::HumanControlled
                    || self.phase == Phase::Disconnected
                        && matches!(self.disconnected_holder, Some(Caller::Human(_))));
        let offer_ok = (self.phase == Phase::ResumeRequested) == self.offered_to.is_some();
        let disc_ok = (self.phase == Phase::Disconnected) == self.disconnected_holder.is_some();
        holder_ok && private_ok && offer_ok && disc_ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(n: &str) -> Caller {
        Caller::Agent(ActorId::parse(&format!("act_{n}")).unwrap())
    }
    fn human(n: &str) -> Caller {
        Caller::Human(ActorId::parse(&format!("act_{n}")).unwrap())
    }
    fn aid(c: &Caller) -> ActorId {
        match c {
            Caller::Agent(a) | Caller::Human(a) => a.clone(),
            _ => unreachable!(),
        }
    }

    #[test]
    fn the_whole_demonstration_flow() {
        let a = agent("a1");
        let h = human("h1");
        let mut c = Control::new();
        assert_eq!(c.phase(), Phase::Paused);

        c.apply(
            &Caller::Application,
            Command::AssignAgent { agent: aid(&a) },
            None,
        )
        .unwrap();
        let agent_epoch = c.epoch();
        c.check_input(&a, agent_epoch).unwrap();

        // A person takes over: the agent's next command, carrying the old
        // epoch, is refused.
        let t = c
            .apply(&h, Command::TakeControl { private: false }, None)
            .unwrap();
        assert_eq!(t.to, Phase::HumanControlled);
        assert_eq!(
            c.check_input(&a, agent_epoch).unwrap_err().code,
            ErrorCode::StaleEpoch
        );
        assert_eq!(
            c.check_input(&a, c.epoch()).unwrap_err().code,
            ErrorCode::NotController
        );
        c.check_input(&h, c.epoch()).unwrap();

        // Private input: agent observation is revoked, and an observation that
        // was in flight is withheld.
        let ticket = c.observation_ticket(&a).unwrap();
        let t = c.apply(&h, Command::EnterPrivate, None).unwrap();
        assert!(t.effects.revoke_agent_observation);
        assert_eq!(t.effects.private_mode, Some(true));
        assert_eq!(
            c.deliver(&a, ticket).unwrap_err().code,
            ErrorCode::ObservationRevoked
        );
        assert_eq!(
            c.check_observe(&a).unwrap_err().code,
            ErrorCode::ObservationRevoked
        );
        assert_eq!(
            c.check_observe(&Caller::Application).unwrap_err().code,
            ErrorCode::ObservationRevoked
        );
        c.check_observe(&h).unwrap();

        // Leaving private mode does not give observation back by itself.
        c.apply(&h, Command::ExitPrivate, None).unwrap();
        assert_eq!(
            c.check_observe(&a).unwrap_err().code,
            ErrorCode::ObservationRevoked
        );

        // The person returns control explicitly; the agent verifies, then
        // accepts at the epoch it verified at.
        c.apply(&h, Command::OfferToAgent { agent: aid(&a) }, None)
            .unwrap();
        assert_eq!(c.phase(), Phase::ResumeRequested);
        c.check_observe(&a).unwrap();
        assert_eq!(
            c.check_input(&a, c.epoch()).unwrap_err().code,
            ErrorCode::NotController
        );
        let verified_at = c.epoch();
        c.apply(&a, Command::AcceptOffer, Some(verified_at))
            .unwrap();
        assert_eq!(c.phase(), Phase::AgentControlled);
        c.check_input(&a, c.epoch()).unwrap();
    }

    #[test]
    fn accepting_needs_the_verified_epoch() {
        let a = agent("a1");
        let h = human("h1");
        let mut c = Control::new();
        c.apply(&h, Command::TakeControl { private: false }, None)
            .unwrap();
        c.apply(&h, Command::OfferToAgent { agent: aid(&a) }, None)
            .unwrap();
        let verified_at = c.epoch();
        assert_eq!(
            c.apply(&a, Command::AcceptOffer, None).unwrap_err().code,
            ErrorCode::InvalidRequest
        );
        // The person withdraws and offers again: the old verification is stale.
        c.apply(&h, Command::WithdrawOffer, None).unwrap();
        c.apply(&h, Command::OfferToAgent { agent: aid(&a) }, None)
            .unwrap();
        assert_eq!(
            c.apply(&a, Command::AcceptOffer, Some(verified_at))
                .unwrap_err()
                .code,
            ErrorCode::StaleEpoch
        );
        // Another agent cannot accept an offer made to this one.
        let b = agent("b2");
        assert_eq!(
            c.apply(&b, Command::AcceptOffer, Some(c.epoch()))
                .unwrap_err()
                .code,
            ErrorCode::ControlConflict
        );
    }

    #[test]
    fn the_application_cannot_give_control_back_after_a_person() {
        let a = agent("a1");
        let h = human("h1");
        let mut c = Control::new();
        c.apply(
            &Caller::Application,
            Command::AssignAgent { agent: aid(&a) },
            None,
        )
        .unwrap();
        c.apply(&h, Command::TakeControl { private: false }, None)
            .unwrap();
        c.apply(&h, Command::Release, None).unwrap();
        assert_eq!(c.phase(), Phase::Paused);
        assert_eq!(
            c.apply(
                &Caller::Application,
                Command::AssignAgent { agent: aid(&a) },
                None
            )
            .unwrap_err()
            .code,
            ErrorCode::ControlConflict
        );
        // Nor can the application pause a person out of control.
        c.apply(&h, Command::TakeControl { private: false }, None)
            .unwrap();
        assert_eq!(
            c.apply(&Caller::Application, Command::Pause, None)
                .unwrap_err()
                .code,
            ErrorCode::ControlConflict
        );
    }

    #[test]
    fn agents_cannot_grant_themselves_control() {
        let a = agent("a1");
        let mut c = Control::new();
        for cmd in [
            Command::AssignAgent { agent: aid(&a) },
            Command::TakeControl { private: false },
            Command::AcceptOffer,
            Command::Reconnect,
            Command::AllowAgentObservation,
            Command::OfferToAgent { agent: aid(&a) },
        ] {
            assert!(
                c.apply(&a, cmd.clone(), Some(c.epoch())).is_err(),
                "{cmd:?}"
            );
        }
        assert_eq!(c.phase(), Phase::Paused);
    }

    #[test]
    fn a_person_disconnecting_never_hands_control_to_the_agent() {
        let a = agent("a1");
        let h = human("h1");
        let mut c = Control::new();
        c.apply(
            &Caller::Application,
            Command::AssignAgent { agent: aid(&a) },
            None,
        )
        .unwrap();
        c.apply(&h, Command::TakeControl { private: true }, None)
            .unwrap();
        let held_at = c.epoch();
        c.apply(
            &Caller::System,
            Command::ConnectionLost { actor: aid(&h) },
            None,
        )
        .unwrap();
        assert_eq!(c.phase(), Phase::Disconnected);
        assert!(c.holder().is_none());
        // The person's own input from before the drop is fenced off too: no
        // replay after reconnecting.
        assert_eq!(
            c.check_input(&h, held_at).unwrap_err().code,
            ErrorCode::StaleEpoch
        );
        assert!(c.apply(&a, Command::Reconnect, None).is_err());
        assert!(c.apply(&Caller::Application, Command::Pause, None).is_err());
        assert!(c
            .apply(
                &Caller::Application,
                Command::AssignAgent { agent: aid(&a) },
                None
            )
            .is_err());
        c.apply(&h, Command::Reconnect, None).unwrap();
        assert_eq!(c.phase(), Phase::HumanControlled);
        assert!(c.is_private(), "private mode survives the reconnect");
    }

    #[test]
    fn a_connection_that_is_not_the_holder_changes_nothing() {
        let a = agent("a1");
        let h = human("h1");
        let mut c = Control::new();
        c.apply(
            &Caller::Application,
            Command::AssignAgent { agent: aid(&a) },
            None,
        )
        .unwrap();
        let before = c.clone();
        let t = c
            .apply(
                &Caller::System,
                Command::ConnectionLost { actor: aid(&h) },
                None,
            )
            .unwrap();
        assert_eq!(t.from, t.to);
        assert_eq!(c, before);
    }

    #[test]
    fn recovery_always_lands_paused_with_no_holder() {
        let a = agent("a1");
        let h = human("h1");
        let mut c = Control::new();
        c.apply(
            &Caller::Application,
            Command::AssignAgent { agent: aid(&a) },
            None,
        )
        .unwrap();
        let restored = c.clone().recover();
        assert_eq!(restored.phase(), Phase::Paused);
        assert!(restored.holder().is_none());
        assert!(restored.epoch() > c.epoch());

        c.apply(&h, Command::TakeControl { private: true }, None)
            .unwrap();
        let json = serde_json::to_string(&c).unwrap();
        let restored: Control = serde_json::from_str::<Control>(&json).unwrap().recover();
        assert_eq!(restored.phase(), Phase::Paused);
        assert!(
            !restored.agent_observation(),
            "private mode's revocation survives a restore"
        );
        assert!(!restored.is_private());
    }

    #[test]
    fn people_take_priority_from_every_live_state() {
        let a = agent("a1");
        let h = human("h1");
        let setups: Vec<fn(&mut Control, &Caller, &Caller)> = vec![
            |_, _, _| {},
            |c, a, _| {
                c.apply(
                    &Caller::Application,
                    Command::AssignAgent { agent: aid(a) },
                    None,
                )
                .unwrap();
            },
            |c, a, _| {
                c.apply(
                    &Caller::Application,
                    Command::AssignAgent { agent: aid(a) },
                    None,
                )
                .unwrap();
                c.apply(a, Command::RequestIntervention, None).unwrap();
            },
            |c, a, h| {
                c.apply(
                    &Caller::Application,
                    Command::AssignAgent { agent: aid(a) },
                    None,
                )
                .unwrap();
                c.apply(a, Command::RequestIntervention, None).unwrap();
                c.apply(h, Command::AcknowledgeIntervention, None).unwrap();
            },
            |c, a, h| {
                c.apply(h, Command::TakeControl { private: false }, None)
                    .unwrap();
                c.apply(h, Command::OfferToAgent { agent: aid(a) }, None)
                    .unwrap();
            },
            |c, a, _| {
                c.apply(
                    &Caller::Application,
                    Command::AssignAgent { agent: aid(a) },
                    None,
                )
                .unwrap();
                c.apply(
                    &Caller::System,
                    Command::ConnectionLost { actor: aid(a) },
                    None,
                )
                .unwrap();
            },
        ];
        for (i, setup) in setups.iter().enumerate() {
            let mut c = Control::new();
            setup(&mut c, &a, &h);
            let before = c.epoch();
            c.apply(&h, Command::TakeControl { private: false }, None)
                .unwrap_or_else(|e| panic!("setup {i}: {e}"));
            assert_eq!(c.phase(), Phase::HumanControlled, "setup {i}");
            assert!(c.epoch() > before);
            assert!(c.check_input(&a, before).is_err());
        }
    }

    #[test]
    fn terminal_states_accept_nothing_but_termination() {
        let h = human("h1");
        let mut c = Control::new();
        c.apply(&Caller::Application, Command::Complete, None)
            .unwrap();
        assert!(c
            .apply(&h, Command::TakeControl { private: false }, None)
            .is_err());
        assert!(c.check_observe(&agent("a1")).is_err());
        c.apply(&Caller::Application, Command::Terminate, None)
            .unwrap();
        assert!(c
            .apply(&Caller::Application, Command::Terminate, None)
            .is_err());
    }

    /// A small deterministic generator, so the random walk below is
    /// reproducible without a dependency.
    struct XorShift(u64);
    impl XorShift {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.0 = x;
            x
        }
        fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
            &items[(self.next() % items.len() as u64) as usize]
        }
    }

    /// Random walks over every command from every caller. After each step:
    /// the invariants hold, the epoch rose exactly when the state changed,
    /// nobody holds input with an old epoch, an agent only ever gains control
    /// by assignment (no person involved) or by accepting an offer, and an
    /// agent never observes in private mode.
    #[test]
    fn random_walks_keep_every_invariant() {
        let agents = [agent("a1"), agent("b2")];
        let humans = [human("h1"), human("h2")];
        let callers: Vec<Caller> = agents
            .iter()
            .chain(humans.iter())
            .cloned()
            .chain([Caller::Application, Caller::System])
            .collect();
        let mut rng = XorShift(0x9e37_79b9_7f4a_7c15);
        for walk in 0..2_000 {
            let mut c = Control::new();
            for _ in 0..40 {
                let caller = rng.pick(&callers).clone();
                let target = aid(rng.pick(&agents));
                let anyone = aid(rng.pick(&[agents[0].clone(), humans[0].clone()]));
                let commands = [
                    Command::AssignAgent {
                        agent: target.clone(),
                    },
                    Command::RequestIntervention,
                    Command::AcknowledgeIntervention,
                    Command::TakeControl {
                        private: rng.next().is_multiple_of(2),
                    },
                    Command::EnterPrivate,
                    Command::ExitPrivate,
                    Command::AllowAgentObservation,
                    Command::OfferToAgent {
                        agent: target.clone(),
                    },
                    Command::WithdrawOffer,
                    Command::AcceptOffer,
                    Command::Release,
                    Command::Pause,
                    Command::ConnectionLost { actor: anyone },
                    Command::Reconnect,
                    Command::Recovered,
                    Command::Complete,
                    Command::Fail,
                    Command::Terminate,
                ];
                let command = rng.pick(&commands).clone();
                let expected = if rng.next().is_multiple_of(3) {
                    Some(Epoch(c.epoch().0.saturating_sub(1)))
                } else {
                    Some(c.epoch())
                };
                let before = c.clone();
                let result = c.apply(&caller, command.clone(), expected);
                assert!(c.invariants_hold(), "walk {walk}: {c:?}");
                match &result {
                    Ok(t) if c != before => {
                        assert!(c.epoch() > before.epoch(), "walk {walk}: {command:?}");
                        assert_eq!(t.effects.fence_before, Some(c.epoch()));
                    }
                    Ok(_) => assert_eq!(c.epoch(), before.epoch()),
                    Err(_) => assert_eq!(c, before, "a refused command changed state"),
                }
                // Gaining control as an agent: only two ways.
                if let Some(Caller::Agent(_)) = c.holder() {
                    if before.holder() != c.holder() {
                        let ok = matches!(command, Command::AssignAgent { .. })
                            && !before.human_involved
                            || matches!(command, Command::AcceptOffer)
                            || matches!(command, Command::Reconnect)
                                && before.disconnected_holder.as_ref() == c.holder();
                        assert!(ok, "walk {walk}: agent gained control by {command:?}");
                    }
                }
                for a in &agents {
                    if c.is_private() {
                        assert!(c.check_observe(a).is_err());
                    }
                    assert!(
                        c.check_input(a, before.epoch()).is_err() || before.epoch() == c.epoch()
                    );
                }
            }
        }
    }
}
