use tddy_coding_agent_specs_api::api::TurnInputSlot;
use tddy_coding_agent_specs_files::terminal_keys::is_key_name;

/// Why `slot` cannot be delivered by: a terminal paste whose submit key is not a key name.
pub(crate) fn validate_turn_input_slot(slot: &TurnInputSlot) -> Result<(), String> {
    match slot {
        TurnInputSlot::TerminalPaste { submit_key } if !is_key_name(submit_key) => Err(format!(
            "submit_key {submit_key:?} is not a key name: key names are case-sensitive, as in Enter, C-c or F1"
        )),
        _ => Ok(()),
    }
}
