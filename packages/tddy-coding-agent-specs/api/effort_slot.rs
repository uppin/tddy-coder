//! `coding_agent.effort`: the reasoning effort levels a session of the agent can be started at, and
//! how its launch carries the chosen one (`#orchestrators` 3/11).
//!
//! ```yaml
//! effort: { levels: [low, medium, high], default: medium, flag: --effort }
//! effort: { levels: [low, high], env: AGENT_EFFORT }
//! ```
//!
//! The levels are the agent's own words, so the slot is the only place that names them: a picker,
//! the start check and the launch all read it. An agent without the slot takes no effort.

use serde::{Deserialize, Serialize};

/// The `effort` slot, as one launch reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "EffortSlotShape", into = "EffortSlotShape")]
pub struct EffortSlot {
    /// Every level the agent takes, in picker order.
    pub levels: Vec<String>,
    /// The level a picker preselects; `None` leaves the agent's own default (an empty effort).
    pub default: Option<String>,
    /// How a chosen level reaches the agent.
    pub carry: EffortCarry,
}

/// How a chosen effort level reaches the agent's process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffortCarry {
    /// As this flag followed by the level (`--effort high`).
    Flag(String),
    /// As this environment variable set to the level.
    Env(String),
}

/// The slot as it is written: the carry is whichever of `flag` / `env` the file names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EffortSlotShape {
    levels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    env: Option<String>,
}

impl TryFrom<EffortSlotShape> for EffortSlot {
    type Error = String;

    fn try_from(shape: EffortSlotShape) -> Result<Self, Self::Error> {
        let carry = match (shape.flag, shape.env) {
            (Some(flag), None) => EffortCarry::Flag(flag),
            (None, Some(env)) => EffortCarry::Env(env),
            (Some(_), Some(_)) => {
                return Err(
                    "effort names both a flag and an env: a level is carried one way".to_string(),
                )
            }
            (None, None) => {
                return Err("effort names neither a flag nor an env to carry the level".to_string())
            }
        };
        Ok(Self {
            levels: shape.levels,
            default: shape.default,
            carry,
        })
    }
}

impl From<EffortSlot> for EffortSlotShape {
    fn from(slot: EffortSlot) -> Self {
        let (flag, env) = match slot.carry {
            EffortCarry::Flag(flag) => (Some(flag), None),
            EffortCarry::Env(env) => (None, Some(env)),
        };
        Self {
            levels: slot.levels,
            default: slot.default,
            flag,
            env,
        }
    }
}
