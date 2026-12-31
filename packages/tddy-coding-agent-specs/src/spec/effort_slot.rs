//! What a `coding_agent.effort` slot must hold to load. The slot itself is a value of the
//! interface (`api/`).

use tddy_coding_agent_specs_api::api::EffortSlot;

/// Why `slot` cannot be loaded: no levels, a level that is blank or named twice, or a `default`
/// that is not one of its levels. `Ok` for a slot a launch can carry. (Naming both a `flag` and an
/// `env`, or neither, is refused as the slot is read.)
pub(crate) fn validate_effort_slot(slot: &EffortSlot) -> Result<(), String> {
    if slot.levels.is_empty() {
        return Err("declares no levels".to_string());
    }
    let mut seen: Vec<&str> = Vec::new();
    for level in &slot.levels {
        if level.trim().is_empty() {
            return Err("a level is blank".to_string());
        }
        if seen.contains(&level.as_str()) {
            return Err(format!("level {level} is named twice"));
        }
        seen.push(level);
    }
    if let Some(default) = &slot.default {
        if !slot.levels.contains(default) {
            return Err(format!(
                "default {default} is not one of its levels ({})",
                slot.levels.join(", ")
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use tddy_coding_agent_specs_api::api::EffortCarry;

    use super::*;

    /// The slot written as the YAML flow mapping `yaml`, read and then validated as a load does.
    fn a_loaded_slot(yaml: &str) -> Result<EffortSlot, String> {
        let slot: EffortSlot = serde_yaml::from_str(yaml).map_err(|e| e.to_string())?;
        validate_effort_slot(&slot)?;
        Ok(slot)
    }

    #[test]
    fn a_slot_carried_by_an_env_variable_reads_as_that_variable() {
        // When
        let slot = a_loaded_slot("{ levels: [low, high], default: low, env: LARK_EFFORT }");

        // Then — guard: the shape is read today
        assert_eq!(
            slot,
            Ok(EffortSlot {
                levels: vec!["low".to_string(), "high".to_string()],
                default: Some("low".to_string()),
                carry: EffortCarry::Env("LARK_EFFORT".to_string()),
            })
        );
    }

    #[test]
    fn a_slot_naming_both_a_flag_and_an_env_is_refused() {
        // When
        let refused = a_loaded_slot("{ levels: [low], flag: --effort, env: LARK_EFFORT }");

        // Then — guard: refused as the slot is read
        assert!(
            refused
                .as_ref()
                .is_err_and(|message| message.contains("both a flag and an env")),
            "{refused:?}"
        );
    }

    #[test]
    fn a_slot_with_no_levels_is_refused() {
        // When
        let refused = a_loaded_slot("{ levels: [], flag: --effort }");

        // Then
        assert_eq!(refused, Err("declares no levels".to_string()));
    }

    #[test]
    fn a_slot_naming_a_level_twice_is_refused_naming_it() {
        // When
        let refused = a_loaded_slot("{ levels: [low, high, low], flag: --effort }");

        // Then
        assert_eq!(refused, Err("level low is named twice".to_string()));
    }

    #[test]
    fn a_slot_with_a_blank_level_is_refused() {
        // When
        let refused = a_loaded_slot("{ levels: [low, \" \"], flag: --effort }");

        // Then
        assert_eq!(refused, Err("a level is blank".to_string()));
    }

    #[test]
    fn a_default_that_is_not_one_of_the_levels_is_refused_naming_both() {
        // When
        let refused = a_loaded_slot("{ levels: [low, high], default: medium, flag: --effort }");

        // Then
        assert_eq!(
            refused,
            Err("default medium is not one of its levels (low, high)".to_string())
        );
    }
}
