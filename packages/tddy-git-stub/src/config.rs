//! Repository-local git config files and the `-c key=value` overrides on top of them. The user's
//! global and system config are never read: a test's answer must not depend on the host.

use std::fs;
use std::path::{Path, PathBuf};

use crate::fail::{Fail, R};

/// A config key split into git's three parts, normalised (section and key lower-cased).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub section: String,
    pub sub: Option<String>,
    pub name: String,
}

impl Key {
    /// `a.b` / `a.sub.b`; `None` when the key has no section.
    pub fn parse(text: &str) -> Option<Key> {
        let first = text.find('.')?;
        let last = text.rfind('.')?;
        let name = &text[last + 1..];
        if name.is_empty() || first == 0 {
            return None;
        }
        let sub = (last > first).then(|| text[first + 1..last].to_string());
        Some(Key {
            section: text[..first].to_ascii_lowercase(),
            sub,
            name: name.to_ascii_lowercase(),
        })
    }

    /// The key as `--list` prints it.
    pub fn text(&self) -> String {
        match &self.sub {
            Some(sub) => format!("{}.{sub}.{}", self.section, self.name),
            None => format!("{}.{}", self.section, self.name),
        }
    }
}

#[derive(Clone, Debug)]
struct Line {
    raw: String,
    /// Header of the section this line opens, when it is a header.
    header: Option<(String, Option<String>)>,
    /// The entry this line holds, when it is one.
    entry: Option<(Key, Option<String>)>,
}

/// One config file, kept line by line so an edit leaves the rest as it was.
pub struct ConfigFile {
    path: PathBuf,
    lines: Vec<Line>,
}

impl ConfigFile {
    pub fn load(path: &Path) -> R<ConfigFile> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.into()),
        };
        let mut lines = Vec::new();
        let mut section: Option<(String, Option<String>)> = None;
        for raw in text.lines() {
            let mut line = Line {
                raw: raw.to_string(),
                header: None,
                entry: None,
            };
            let trimmed = raw.trim();
            if trimmed.starts_with('[') {
                section = parse_header(trimmed);
                line.header = section.clone();
            } else if let Some(section) = &section {
                line.entry = parse_entry(trimmed, section);
            }
            lines.push(line);
        }
        Ok(ConfigFile {
            path: path.to_path_buf(),
            lines,
        })
    }

    pub fn save(&self) -> R<()> {
        let mut text = String::new();
        for line in &self.lines {
            text.push_str(&line.raw);
            text.push('\n');
        }
        crate::store::write_atomically(&self.path, text.as_bytes())?;
        Ok(())
    }

    /// Every entry in file order.
    pub fn entries(&self) -> Vec<(Key, Option<String>)> {
        self.lines.iter().filter_map(|l| l.entry.clone()).collect()
    }

    pub fn get_all(&self, key: &Key) -> Vec<Option<String>> {
        self.entries()
            .into_iter()
            .filter(|(k, _)| k == key)
            .map(|(_, v)| v)
            .collect()
    }

    /// Set `key` to `value`: replace its one entry, or add it. More than one entry is an error.
    pub fn set(&mut self, key: &Key, value: &str) -> R<()> {
        let at: Vec<usize> = self.positions(key);
        match at.as_slice() {
            [] => self.add(key, value),
            [one] => {
                self.lines[*one] = entry_line(key, value);
                Ok(())
            }
            _ => Err(Fail::Raw(
                5,
                format!("warning: {name} has multiple values\nerror: cannot overwrite multiple values with a single value\n       Use a regexp, --add or --replace-all to change {name}.\n", name = key.text()),
            )),
        }
    }

    /// Append `key = value` at the end of its section, opening the section when absent.
    pub fn add(&mut self, key: &Key, value: &str) -> R<()> {
        let new_line = entry_line(key, value);
        let last_in_section = self.lines.iter().rposition(|l| {
            l.entry.as_ref().is_some_and(|(k, _)| same_section(k, key))
                || l.header.as_ref() == Some(&(key.section.clone(), key.sub.clone()))
        });
        match last_in_section {
            Some(i) => self.lines.insert(i + 1, new_line),
            None => {
                self.lines.push(header_line(key));
                self.lines.push(new_line);
            }
        }
        Ok(())
    }

    /// Remove every entry of `key`; the number removed.
    pub fn unset(&mut self, key: &Key) -> usize {
        let at = self.positions(key);
        for i in at.iter().rev() {
            self.lines.remove(*i);
        }
        self.drop_empty_sections();
        at.len()
    }

    fn positions(&self, key: &Key) -> Vec<usize> {
        (0..self.lines.len())
            .filter(|i| self.lines[*i].entry.as_ref().is_some_and(|(k, _)| k == key))
            .collect()
    }

    fn drop_empty_sections(&mut self) {
        let mut i = 0;
        while i < self.lines.len() {
            let empty = self.lines[i].header.is_some()
                && self
                    .lines
                    .get(i + 1)
                    .is_none_or(|next| next.header.is_some());
            if empty {
                self.lines.remove(i);
            } else {
                i += 1;
            }
        }
    }
}

fn same_section(a: &Key, b: &Key) -> bool {
    a.section == b.section && a.sub == b.sub
}

fn header_line(key: &Key) -> Line {
    let raw = match &key.sub {
        Some(sub) => format!(
            "[{} \"{}\"]",
            key.section,
            sub.replace('\\', "\\\\").replace('"', "\\\"")
        ),
        None => format!("[{}]", key.section),
    };
    Line {
        raw,
        header: Some((key.section.clone(), key.sub.clone())),
        entry: None,
    }
}

fn entry_line(key: &Key, value: &str) -> Line {
    Line {
        raw: format!("\t{} = {}", key.name, format_value(value)),
        header: None,
        entry: Some((key.clone(), Some(value.to_string()))),
    }
}

fn format_value(value: &str) -> String {
    let needs_quotes = value.starts_with(' ')
        || value.ends_with(' ')
        || value.contains(['#', ';', '"', '\\', '\n', '\t']);
    if !needs_quotes {
        return value.to_string();
    }
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\t', "\\t");
    format!("\"{escaped}\"")
}

fn parse_header(line: &str) -> Option<(String, Option<String>)> {
    let inner = line.strip_prefix('[')?.split(']').next()?;
    match inner.split_once(' ') {
        Some((section, rest)) => {
            let sub = rest.trim().strip_prefix('"')?.strip_suffix('"')?;
            let sub = sub.replace("\\\"", "\"").replace("\\\\", "\\");
            Some((section.to_ascii_lowercase(), Some(sub)))
        }
        None => match inner.split_once('.') {
            Some((section, sub)) => Some((section.to_ascii_lowercase(), Some(sub.to_string()))),
            None => Some((inner.trim().to_ascii_lowercase(), None)),
        },
    }
}

fn parse_entry(line: &str, section: &(String, Option<String>)) -> Option<(Key, Option<String>)> {
    if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
        return None;
    }
    let (name, value) = match line.split_once('=') {
        Some((name, value)) => (name.trim(), Some(parse_value(value.trim()))),
        None => (line.trim(), None),
    };
    Some((
        Key {
            section: section.0.clone(),
            sub: section.1.clone(),
            name: name.to_ascii_lowercase(),
        },
        value,
    ))
}

fn parse_value(raw: &str) -> String {
    let mut out = String::new();
    let mut quoted = false;
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => quoted = !quoted,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('b') => out.push('\u{8}'),
                Some(other) => out.push(other),
                None => {}
            },
            '#' | ';' if !quoted => break,
            other => out.push(other),
        }
    }
    if quoted {
        out
    } else {
        out.trim_end().to_string()
    }
}

/// `true`/`yes`/`on`/`1` and `false`/`no`/`off`/`0`/empty; `None` for anything else. An entry with
/// no `=` (`None` value) is true.
pub fn parse_bool(value: Option<&str>) -> Option<bool> {
    match value?.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" => Some(true),
        "false" | "no" | "off" | "0" | "" => Some(false),
        _ => None,
    }
}

/// Whether `name` is one of git's `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_<n>` /
/// `GIT_CONFIG_VALUE_<n>` variables.
pub fn is_config_env_var(name: &str) -> bool {
    if name == "GIT_CONFIG_COUNT" {
        return true;
    }
    name.strip_prefix("GIT_CONFIG_KEY_")
        .or_else(|| name.strip_prefix("GIT_CONFIG_VALUE_"))
        .is_some_and(|idx| !idx.is_empty() && idx.chars().all(|c| c.is_ascii_digit()))
}

/// Config entries carried in `GIT_CONFIG_COUNT` / `GIT_CONFIG_KEY_<i>` / `GIT_CONFIG_VALUE_<i>`.
pub fn env_config_entries(env: &[(String, String)]) -> Result<Vec<(String, String)>, String> {
    let get = |name: &str| {
        env.iter()
            .rfind(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };
    let Some(raw_count) = get("GIT_CONFIG_COUNT") else {
        return Ok(Vec::new());
    };
    let count: usize = raw_count
        .parse()
        .map_err(|_| format!("invalid GIT_CONFIG_COUNT={raw_count:?}"))?;
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let key_var = format!("GIT_CONFIG_KEY_{i}");
        let val_var = format!("GIT_CONFIG_VALUE_{i}");
        let key = get(&key_var).ok_or_else(|| format!("missing {key_var}"))?;
        let val = get(&val_var).unwrap_or("");
        entries.push((key.to_string(), val.to_string()));
    }
    Ok(entries)
}

/// The config an invocation sees: `-c` overrides over one repository's file.
pub struct Config {
    overrides: Vec<(Key, String)>,
    pub file: Option<ConfigFile>,
}

impl Config {
    pub fn new(overrides: &[(String, String)], file: Option<ConfigFile>) -> R<Config> {
        let mut parsed = Vec::new();
        for (k, v) in overrides {
            let key = Key::parse(k)
                .ok_or_else(|| Fail::Error(1, format!("key does not contain a section: {k}")))?;
            parsed.push((key, v.clone()));
        }
        Ok(Config {
            overrides: parsed,
            file,
        })
    }

    /// Every value of `key`, oldest first: the file's, then the overrides'.
    pub fn all(&self, key: &str) -> Vec<Option<String>> {
        let Some(key) = Key::parse(key) else {
            return Vec::new();
        };
        let mut values = self
            .file
            .as_ref()
            .map(|f| f.get_all(&key))
            .unwrap_or_default();
        values.extend(
            self.overrides
                .iter()
                .filter(|(k, _)| *k == key)
                .map(|(_, v)| Some(v.clone())),
        );
        values
    }

    /// The last value of `key` (`Some(None)` for a key with no `=`).
    pub fn get(&self, key: &str) -> Option<Option<String>> {
        self.all(key).pop()
    }

    pub fn string(&self, key: &str) -> Option<String> {
        self.get(key).flatten()
    }

    pub fn bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(|v| parse_bool(v.as_deref()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_with(text: &str) -> (tempfile::TempDir, ConfigFile) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config");
        fs::write(&path, text).unwrap();
        let file = ConfigFile::load(&path).unwrap();
        (dir, file)
    }

    fn key(text: &str) -> Key {
        Key::parse(text).unwrap()
    }

    #[test]
    fn a_three_part_key_has_a_subsection() {
        // Given / When
        let parsed = key("remote.Origin.UploadPack");
        // Then
        assert_eq!(parsed.section, "remote");
        assert_eq!(parsed.sub.as_deref(), Some("Origin"));
        assert_eq!(parsed.name, "uploadpack");
    }

    #[test]
    fn setting_a_new_key_opens_its_section_and_a_second_set_replaces_it() {
        // Given
        let (_dir, mut file) = file_with("[core]\n\tbare = false\n");
        // When
        file.set(&key("user.name"), "Ada").unwrap();
        file.set(&key("user.name"), "Grace").unwrap();
        // Then
        assert_eq!(file.get_all(&key("user.name")), vec![Some("Grace".into())]);
        assert_eq!(file.lines.len(), 4);
    }

    #[test]
    fn unsetting_the_last_key_of_a_section_removes_the_section() {
        // Given
        let (_dir, mut file) = file_with("[core]\n\tbare = false\n[user]\n\tname = Ada\n");
        // When
        let removed = file.unset(&key("user.name"));
        // Then
        assert_eq!(removed, 1);
        assert_eq!(file.lines.len(), 2);
    }

    #[test]
    fn an_override_wins_over_the_file() {
        // Given
        let (_dir, file) = file_with("[user]\n\tname = Ada\n");
        let config = Config::new(&[("user.name".into(), "Cli".into())], Some(file)).unwrap();
        // When
        let name = config.string("user.name");
        // Then
        assert_eq!(name.as_deref(), Some("Cli"));
    }

    #[test]
    fn a_quoted_value_with_a_comment_character_survives_a_round_trip() {
        // Given
        let (_dir, mut file) = file_with("");
        // When
        file.set(&key("a.b"), "x # y").unwrap();
        // Then
        assert_eq!(file.lines[1].raw, "\tb = \"x # y\"");
        assert_eq!(file.get_all(&key("a.b")), vec![Some("x # y".into())]);
    }

    #[test]
    fn recognises_git_config_count_key_and_value_env_variables() {
        // Then
        assert!(is_config_env_var("GIT_CONFIG_COUNT"));
        assert!(is_config_env_var("GIT_CONFIG_KEY_0"));
        assert!(is_config_env_var("GIT_CONFIG_VALUE_12"));
        assert!(!is_config_env_var("GIT_CONFIG_KEY_"));
        assert!(!is_config_env_var("GIT_CONFIG_KEY_abc"));
        assert!(!is_config_env_var("GIT_CONFIG_GLOBAL"));
    }

    #[test]
    fn parses_numbered_git_config_env_entries_in_index_order() {
        // Given
        let env = vec![
            ("GIT_CONFIG_COUNT".into(), "2".into()),
            ("GIT_CONFIG_KEY_0".into(), "credential.helper".into()),
            ("GIT_CONFIG_VALUE_0".into(), "".into()),
            ("GIT_CONFIG_KEY_1".into(), "credential.helper".into()),
            ("GIT_CONFIG_VALUE_1".into(), "/bin/helper".into()),
        ];
        // When
        let entries = env_config_entries(&env).unwrap();
        // Then
        assert_eq!(
            entries,
            vec![
                ("credential.helper".into(), "".into()),
                ("credential.helper".into(), "/bin/helper".into()),
            ]
        );
    }

    #[test]
    fn rejects_invalid_count_or_missing_key_in_git_config_env() {
        let bad_count = vec![("GIT_CONFIG_COUNT".into(), "nope".into())];
        assert!(env_config_entries(&bad_count).is_err());

        let missing_key = vec![("GIT_CONFIG_COUNT".into(), "1".into())];
        assert!(env_config_entries(&missing_key).is_err());
    }
}
