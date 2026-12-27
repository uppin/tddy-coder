//! The `PreToolUse` guard against killing processes by pattern on a shared host.
//!
//! Every agent session on a host shares one OS user, so a pattern kill reaches other sessions'
//! agents, the daemon's spawn worker and their terminals. On 2026-12-26 one agent ran
//! `pkill -f 'du -sk' -u <user>`. BSD `pkill` (macOS) stops reading options at the first operand,
//! so `-u` and `<user>` became two more `-f` patterns: SIGTERM went to every process whose command
//! line held the user's name — every local agent, and Tddy Desktop's spawn worker, after which no
//! project could be created until the app restarted.
//!
//! [`refusal_for`] refuses a Bash command that runs
//! - `pkill` with `-f` / `--full` (match against whole command lines), anywhere in its options; or
//! - `pkill` or `pgrep` with an option after the pattern, which BSD reads as another pattern.
//!
//! `pgrep -f` before the pattern stays allowed: it only lists, and listing exactly what a kill would
//! reach is the safe way to choose pids.
//!
//! The command is read the way a shell splits it — quotes, escapes, `;` `&&` `||` `|` `&`, `$(…)`,
//! backticks, redirections and comments — closely enough to find each simple command, not as a full
//! shell parser.

/// Why `command` is refused, or `None` when it kills nothing by pattern.
#[must_use]
pub fn refusal_for(command: &str) -> Option<String> {
    simple_commands(command)
        .iter()
        .map(Vec::as_slice)
        .find_map(refusal_of_simple_command)
}

/// Claude Code's `PreToolUse` decision refusing the tool call in `stdin_json`, or `None` when it is
/// not a Bash call the guard refuses.
#[must_use]
pub fn claude_denial(stdin_json: &str) -> Option<String> {
    let event: serde_json::Value = serde_json::from_str(stdin_json).ok()?;
    if event.get("tool_name")?.as_str()? != "Bash" {
        return None;
    }
    let command = event.get("tool_input")?.get("command")?.as_str()?;
    let reason = refusal_for(command)?;
    Some(
        serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            }
        })
        .to_string(),
    )
}

/// Words that may precede the program of a simple command without being it.
const SHELL_KEYWORDS: &[&str] = &[
    "!", "{", "}", "if", "then", "elif", "else", "while", "until", "do", "time",
];

/// Programs that run the program named after them (and their own options).
const WRAPPERS: &[&str] = &[
    "sudo",
    "doas",
    "env",
    "nice",
    "nohup",
    "exec",
    "command",
    "timeout",
    "xargs",
    "caffeinate",
];

/// `pkill` / `pgrep` options, of either the BSD or the procps implementation, that take a value.
const VALUED_SHORT_OPTIONS: &str = "FGgjMNPstUudOr";

/// Long options (procps) that take their value as the next word unless written `--opt=value`.
const VALUED_LONG_OPTIONS: &[&str] = &[
    "--signal",
    "--euid",
    "--uid",
    "--group",
    "--pgroup",
    "--session",
    "--terminal",
    "--parent",
    "--pidfile",
    "--delimiter",
    "--ns",
    "--nslist",
    "--older",
    "--runstates",
];

fn refusal_of_simple_command(words: &[String]) -> Option<String> {
    let (program, args) = process_matcher_in(words)?;
    let options = read_options(args);
    if program == "pkill" && options.full {
        return Some(format!(
            "`pkill -f` matches its pattern against the whole command line of every process of \
             this user, and on this host every agent session shares that user: it reaches other \
             sessions' agents, the daemon's spawn worker and their terminals (on 2026-12-26 a \
             pattern kill SIGTERMed every agent on the host and broke project creation). Kill only \
             processes you started: keep `$!` and `kill` that pid, or list with `pgrep -lf '<pattern>'` \
             (options before the pattern), read the list, and `kill` the exact pids. Refused: {}",
            words.join(" ")
        ));
    }
    if let Some(option) = options.after_pattern {
        return Some(format!(
            "`{program}` has an option (`{option}`) after its pattern. On macOS (BSD) option parsing \
             stops at the first pattern, so `{option}` and every word after it become more patterns, \
             not options — `pkill -f 'du -sk' -u <user>` killed every process whose command line \
             held the user name. Put every option before the pattern. Refused: {}",
            words.join(" ")
        ));
    }
    None
}

/// The `pkill` / `pgrep` a simple command runs — directly, or through a wrapper such as `sudo` —
/// and the words after it.
fn process_matcher_in(words: &[String]) -> Option<(&'static str, &[String])> {
    let mut index = 0;
    let mut wrapped = false;
    while index < words.len() {
        let word = words[index].as_str();
        if let Some(width) = redirection_width(word) {
            index += width;
            continue;
        }
        let name = basename(word);
        if name == "pkill" || name == "pgrep" {
            let program = if name == "pkill" { "pkill" } else { "pgrep" };
            return Some((program, &words[index + 1..]));
        }
        if is_assignment(word) || SHELL_KEYWORDS.contains(&word) {
            index += 1;
            continue;
        }
        if WRAPPERS.contains(&name) {
            wrapped = true;
            index += 1;
            continue;
        }
        if !wrapped {
            // The program is something else; whatever follows is its arguments.
            return None;
        }
        // A wrapper's own option or value (`sudo -u root`, `timeout 5`, `nice -n 10`).
        index += 1;
    }
    None
}

struct Options {
    /// `-f` / `--full` appeared, before or after the pattern.
    full: bool,
    /// The first option written after the pattern.
    after_pattern: Option<String>,
}

fn read_options(args: &[String]) -> Options {
    let mut options = Options {
        full: false,
        after_pattern: None,
    };
    let mut seen_pattern = false;
    let mut end_of_options = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if let Some(width) = redirection_width(arg) {
            index += width;
            continue;
        }
        if !end_of_options && arg == "--" {
            end_of_options = true;
            index += 1;
            continue;
        }
        let is_option = !end_of_options && arg.len() > 1 && arg.starts_with('-');
        if !is_option {
            seen_pattern = true;
            index += 1;
            continue;
        }
        if seen_pattern && options.after_pattern.is_none() {
            options.after_pattern = Some(arg.to_string());
        }
        if let Some(long) = arg.strip_prefix("--") {
            if long == "full" {
                options.full = true;
            }
            let takes_next = !arg.contains('=') && VALUED_LONG_OPTIONS.contains(&arg);
            index += if takes_next { 2 } else { 1 };
            continue;
        }
        let cluster = &arg[1..];
        if is_signal(cluster) {
            index += 1;
            continue;
        }
        let mut takes_next = false;
        for (at, letter) in cluster.char_indices() {
            if letter == 'f' {
                options.full = true;
            }
            if VALUED_SHORT_OPTIONS.contains(letter) {
                // The rest of the cluster is the value; with none, the next word is.
                takes_next = at + letter.len_utf8() == cluster.len();
                break;
            }
        }
        index += if takes_next { 2 } else { 1 };
    }
    options
}

/// `-9`, `-HUP`, `-SIGTERM`: a signal given as an option, never a cluster of flags. A single
/// capital (`-U 501`, `-P 1`) is an option, since no signal name is that short.
fn is_signal(cluster: &str) -> bool {
    let all_digits = !cluster.is_empty() && cluster.chars().all(|c| c.is_ascii_digit());
    let a_name = cluster.len() >= 3
        && cluster
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    all_digits || a_name
}

/// `NAME=value` before a program.
fn is_assignment(word: &str) -> bool {
    match word.split_once('=') {
        Some((name, _)) => {
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && !name.starts_with(|c: char| c.is_ascii_digit())
        }
        None => false,
    }
}

/// How many words a redirection takes: 1 when its target is attached (`2>/dev/null`, `2>&1`), 2
/// when it is the next word (`> out`), `None` when `word` is no redirection.
fn redirection_width(word: &str) -> Option<usize> {
    let operator = word.trim_start_matches(|c: char| c.is_ascii_digit());
    let operator_len = ["&>>", "&>", ">>", ">&", "<&", "<<", ">", "<"]
        .iter()
        .find(|op| operator.starts_with(**op))?
        .len();
    Some(if operator.len() == operator_len { 2 } else { 1 })
}

fn basename(word: &str) -> &str {
    match word.rsplit_once('/') {
        Some((_, name)) => name,
        None => word,
    }
}

/// The simple commands of `script`, each as its words after quote removal.
fn simple_commands(script: &str) -> Vec<Vec<String>> {
    let mut commands = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = script.chars().peekable();

    fn end_word(word: &mut String, in_word: &mut bool, words: &mut Vec<String>) {
        if *in_word {
            words.push(std::mem::take(word));
            *in_word = false;
        }
    }
    fn end_command(words: &mut Vec<String>, commands: &mut Vec<Vec<String>>) {
        if !words.is_empty() {
            commands.push(std::mem::take(words));
        }
    }

    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                in_word = true;
                for quoted in chars.by_ref() {
                    if quoted == '\'' {
                        break;
                    }
                    word.push(quoted);
                }
            }
            '"' => {
                in_word = true;
                while let Some(quoted) = chars.next() {
                    match quoted {
                        '"' => break,
                        '\\' => {
                            if let Some(escaped) = chars.next() {
                                word.push(escaped);
                            }
                        }
                        _ => word.push(quoted),
                    }
                }
            }
            '\\' => {
                if let Some(escaped) = chars.next() {
                    if escaped != '\n' {
                        in_word = true;
                        word.push(escaped);
                    }
                }
            }
            '#' if !in_word => {
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        break;
                    }
                }
                end_word(&mut word, &mut in_word, &mut words);
                end_command(&mut words, &mut commands);
            }
            '&' if word.ends_with('>') || word.ends_with('<') || chars.peek() == Some(&'>') => {
                // `2>&1`, `>&2`, `&>file`: part of a redirection, not a separator.
                in_word = true;
                word.push(c);
            }
            '$' if chars.peek() == Some(&'(') => {
                chars.next();
                end_word(&mut word, &mut in_word, &mut words);
                end_command(&mut words, &mut commands);
            }
            ';' | '&' | '|' | '(' | ')' | '`' | '\n' => {
                end_word(&mut word, &mut in_word, &mut words);
                end_command(&mut words, &mut commands);
            }
            c if c.is_whitespace() => end_word(&mut word, &mut in_word, &mut words),
            _ => {
                in_word = true;
                word.push(c);
            }
        }
    }
    end_word(&mut word, &mut in_word, &mut words);
    end_command(&mut words, &mut commands);
    commands
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(command: &str) -> String {
        refusal_for(command).unwrap_or_else(|| panic!("`{command}` must be refused"))
    }

    fn allowed(command: &str) {
        assert_eq!(refusal_for(command), None, "`{command}` must be allowed");
    }

    #[test]
    fn the_incident_command_is_refused() {
        let reason = refused("pkill -f 'du -sk' -u <user> 2>/dev/null; S=/tmp/x; cat $S/orph.txt");
        assert!(reason.contains("pkill -f"), "{reason}");
    }

    #[test]
    fn any_pkill_dash_f_is_refused_wherever_the_f_sits() {
        for command in [
            "pkill -f snap.sh",
            "pkill -f \"Cypress\"",
            "pkill -lf vite",
            "pkill -9 -f node",
            "pkill --full cargo",
            "/usr/bin/pkill -f x",
            "sudo pkill -f x",
            "sudo -u root pkill -f x",
            "timeout 5 pkill -f x",
            "cd /repo && pkill -f \"bazel\" || true",
            "echo start; pkill -f x &",
            "X=$(pkill -f x)",
            "if true; then pkill -f x; fi",
        ] {
            refused(command);
        }
    }

    #[test]
    fn an_option_after_the_pattern_is_refused_for_pkill_and_pgrep() {
        for command in [
            "pkill node -u <user>",
            "pkill -x cad-viewer -9",
            "pgrep 'du -sk' -u <user>",
            "pgrep -l vite -f",
        ] {
            let reason = refused(command);
            assert!(reason.contains("after its pattern"), "{command}: {reason}");
        }
    }

    #[test]
    fn listing_and_exact_kills_with_options_first_are_allowed() {
        for command in [
            "pgrep -lf 'tddy-coder/.worktrees/mine'",
            "pgrep -f vite",
            "pgrep -u <user> -l node",
            "pkill -x cad-viewer",
            "pkill -TERM -x cad-viewer",
            "pkill -u <user> -x cad-viewer",
            "kill 12345",
            "pkill -x -- -weird-name",
            "pkill -U 501 -x cad-viewer",
            "pkill -x cad-viewer 2>/dev/null; echo done",
            "pkill -x cad-viewer 2>&1 | tail -1",
            "pkill -x cad-viewer > /dev/null",
        ] {
            allowed(command);
        }
    }

    #[test]
    fn text_that_only_mentions_pkill_is_allowed() {
        for command in [
            "echo 'never pkill -f'",
            "git commit -m 'refuse pkill -f in the hook'",
            "grep -rn pkill docs -n",
            "rg 'pkill -f' .",
            "# pkill -f x\necho hi",
        ] {
            allowed(command);
        }
    }

    #[test]
    fn a_bash_call_is_denied_in_claudes_shape_and_other_tools_pass() {
        // Given the incident's Bash call
        let stdin = serde_json::json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "Bash",
            "tool_input": { "command": "pkill -f 'du -sk' -u <user>" }
        })
        .to_string();

        // When
        let denial: serde_json::Value =
            serde_json::from_str(&claude_denial(&stdin).expect("a denial")).unwrap();

        // Then
        assert_eq!(denial["hookSpecificOutput"]["hookEventName"], "PreToolUse");
        assert_eq!(denial["hookSpecificOutput"]["permissionDecision"], "deny");
        assert!(denial["hookSpecificOutput"]["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .contains("pkill -f"));
        let read = r#"{"hook_event_name":"PreToolUse","tool_name":"Read","tool_input":{"file_path":"pkill -f"}}"#;
        assert_eq!(claude_denial(read), None);
    }
}
