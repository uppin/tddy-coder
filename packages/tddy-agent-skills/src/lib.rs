//! Agent skills: discovering `SKILL.md` files under a project and composing them into prompts.
//! The `/start-<recipe>` grammar the slash menu offers is the `start-slash` part.
//!
//! Extracted from `tddy-core`, which re-exports every module and root item at its old path.

pub mod agent_skills;

pub use agent_skills::{
    agents_skills_scan_cache_token_on, compose_prompt_skill_reference,
    compose_prompt_with_selected_skill, folder_name_matches_frontmatter_name,
    parse_skill_frontmatter, read_skill_markdown_body_for_compose_on,
    scan_skills_at_project_root_on, slash_menu_entries_on, slash_menu_items_on, DiscoveredSkill,
    InvalidSkillEntry, ParsedSkillFrontmatter, SkillMdParseError, SkillScanReport, SlashMenuEntry,
    SlashMenuItem, AGENTS_SKILLS_DIR,
};
