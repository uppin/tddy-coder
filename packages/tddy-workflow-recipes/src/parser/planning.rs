//! The `plan` phase's parser: `PlanningOutput` with its demo-plan types (`DemoPlan`, `DemoStep`,
//! `PortMap`, `DemoMode`) and `parse_planning_response[_with_base]`.

use tddy_session_store_api::api::error::ParseError;

/// Parsed planning output. PRD must include a `## TODO` section (implementation milestones).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PlanningOutput {
    pub prd: String,
    /// PRD/feature name from plan agent (e.g. "Auth Feature").
    pub name: Option<String>,
    /// Discovery data (toolchain, scripts, doc locations) from plan goal.
    pub discovery: Option<tddy_changeset_format::changeset::model::DiscoveryData>,
    /// Demo plan for user verification.
    pub demo_plan: Option<DemoPlan>,
    /// Daemon mode: suggested git branch name for the feature.
    pub branch_suggestion: Option<String>,
    /// Daemon mode: suggested worktree directory name (e.g. "feature-auth").
    pub worktree_suggestion: Option<String>,
    /// Code-discovery knowledge (Code Map, diagrams, docs) to persist as `artifacts/exploration.md`.
    pub exploration: Option<String>,
}

// The demo-plan types are the crate's interface (`api::demo_plan`): a caller reads a plan without
// the recipes.
pub use tddy_workflow_recipes_api::api::demo_plan::{DemoMode, DemoPlan, DemoStep, PortMap};

#[derive(serde::Deserialize)]
struct StructuredPlan {
    pub(crate) goal: Option<String>,
    pub(crate) name: Option<String>,
    pub(crate) prd: Option<String>,
    pub(crate) discovery: Option<tddy_changeset_format::changeset::model::DiscoveryData>,
    pub(crate) demo_plan: Option<DemoPlan>,
    pub(crate) branch_suggestion: Option<String>,
    pub(crate) worktree_suggestion: Option<String>,
    pub(crate) exploration: Option<String>,
}

/// Parse LLM planning response. JSON must come from tddy-tools submit (no inline parsing).
pub fn parse_planning_response_on(
    fs: &dyn tddy_fs_contract::Fs,
    s: &str,
) -> Result<PlanningOutput, ParseError> {
    parse_planning_response_impl(fs, s, None)
}

/// Like parse_planning_response_on but resolves `prd` when it is a path to an MD file (relative to base_path).
pub fn parse_planning_response_with_base_on(
    fs: &dyn tddy_fs_contract::Fs,
    s: &str,
    _base_path: &std::path::Path,
) -> Result<PlanningOutput, ParseError> {
    parse_planning_response_impl(fs, s, Some(_base_path))
}

/// Heuristic: `prd` is a relative markdown file reference, not inline PRD body (which has newlines).
fn prd_value_looks_like_md_file_path(prd: &str) -> bool {
    const MAX_PRD_FILE_PATH_REF_LEN: usize = 260;
    let t = prd.trim();
    t.len() <= MAX_PRD_FILE_PATH_REF_LEN
        && !t.contains('\n')
        && !t.contains('\r')
        && t.ends_with(".md")
}

fn parse_planning_response_impl(
    fs: &dyn tddy_fs_contract::Fs,
    s: &str,
    _base_path: Option<&std::path::Path>,
) -> Result<PlanningOutput, ParseError> {
    let s = s.trim();
    let parsed: StructuredPlan = serde_json::from_str(s)
        .map_err(|e| ParseError::Malformed(format!("invalid JSON: {}", e)))?;
    if parsed.goal.as_deref() != Some("plan") {
        return Err(ParseError::Malformed("goal is not plan".into()));
    }
    let mut prd = parsed
        .prd
        .filter(|x| !x.trim().is_empty())
        .ok_or_else(|| ParseError::Malformed("prd missing or empty".into()))?;
    if let Some(base) = _base_path {
        let path = base.join(prd.trim());
        if fs
            .metadata_follow(&path)
            .map(|m| m.kind == tddy_fs_contract::FsKind::File)
            .unwrap_or(false)
        {
            prd = fs.read_to_string(&path).map_err(|e| {
                ParseError::Malformed(format!("failed to read prd file {}: {}", path.display(), e))
            })?;
        } else if prd_value_looks_like_md_file_path(&prd) {
            return Err(ParseError::Malformed(format!(
                "prd references markdown file {:?} but no such file was found under {}",
                prd.trim(),
                base.display()
            )));
        }
    }
    Ok(PlanningOutput {
        prd,
        name: parsed.name.filter(|s| !s.is_empty()),
        discovery: parsed.discovery,
        demo_plan: parsed.demo_plan,
        branch_suggestion: parsed.branch_suggestion.filter(|s| !s.is_empty()),
        worktree_suggestion: parsed.worktree_suggestion.filter(|s| !s.is_empty()),
        exploration: parsed.exploration.filter(|s| !s.trim().is_empty()),
    })
}
