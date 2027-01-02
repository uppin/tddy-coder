//! What a caller names to read a coding agent's spec, without loading, validating or rendering one:
//! the values of the `coding_agent` section, the methods that only read them, and the
//! [`CodingAgents`] lookup port.

mod acp;
mod activity_slot;
pub mod agent_files;
mod argv;
mod capability;
mod coding_agents;
pub mod conversation;
mod effort_slot;
mod headless_section;
mod model_report_slot;
mod route_slot;
pub mod session_type;
mod slot_shapes;
mod spec;
mod turn_input_slot;
mod variant;

pub use acp::AcpSection;
pub use activity_slot::{
    worktree_slug, ActivitySlot, ActivitySource, EmitRule, EntryKind, HookMessageSource, LineRule,
    SpokenRole, TranscriptEntry, TranscriptPathVars, TranscriptSource, TRANSCRIPT_PATH_VARIABLES,
};
pub use argv::{CuratedModel, ModelsSection};
pub use capability::Capability;
pub use coding_agents::{CodingAgents, NoCodingAgents};
pub use effort_slot::{EffortCarry, EffortSlot};
pub use headless_section::{HeadlessPermissionPolicy, HeadlessSection};
pub use model_report_slot::ModelReportSource;
pub use route_slot::{Placement, PlacementError, ResumeSlot, RouteSlot};
pub use slot_shapes::{
    FlagSlot, HooksSlot, InstructionsSlot, McpFormat, McpSlot, OverlayInstructionsSlot,
    SettingsPermissionsSlot, ToolSlot, Unsupported,
};
pub use spec::{CodingAgentSection, CodingAgentSpec, PeerNameSlot, DEFAULT_ANSWER_WAIT_SECS};
pub use turn_input_slot::TurnInputSlot;
pub use variant::AgentVariant;
