//! The Vite server a development run loads its dashboard from.
//!
//! `./desktop-dev` starts Vite on an ephemeral port and hands the URL to this application through
//! [`DEV_URL_ENV_VAR`], which lands in the Tauri context's `build.devUrl` before the app is built
//! (`lib.rs`). An environment variable rather than a pinned port, so two checkouts can run desktop
//! development at once. The parsing lives here as one pure function so the rule — a value that is
//! not a URL is an error, never a silent default — is tested directly.

use tauri::Url;

/// The environment variable `./desktop-dev` sets for the development binary.
pub const DEV_URL_ENV_VAR: &str = "TDDY_DESKTOP_DEV_URL";

/// The dev server to load the dashboard from, parsed from the raw variable's value.
///
/// `None` for a variable that is unset or blank (nothing asked for a dev server); an error for a
/// value that names something that is not a URL — a typo must stop the run, not quietly open an
/// empty window.
pub fn dev_server_url(raw: Option<&str>) -> anyhow::Result<Option<Url>> {
    let Some(trimmed) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(None);
    };
    let url = Url::parse(trimmed)
        .map_err(|error| anyhow::anyhow!("{DEV_URL_ENV_VAR} is not a URL: {trimmed}: {error}"))?;
    Ok(Some(url))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unset_variable_names_no_dev_server() {
        // Given an unset variable
        // When it is parsed
        let parsed = dev_server_url(None).expect("an unset variable parses");

        // Then the dashboard has no dev server to load
        assert_eq!(parsed, None);
    }

    #[test]
    fn a_blank_variable_names_no_dev_server() {
        // Given a variable set to whitespace only
        // When it is parsed
        let parsed = dev_server_url(Some("   ")).expect("a blank value parses");

        // Then the dashboard has no dev server to load
        assert_eq!(parsed, None);
    }

    #[test]
    fn a_url_names_that_server() {
        // Given the URL `./desktop-dev` started Vite on
        // When it is parsed
        let parsed = dev_server_url(Some("http://localhost:4173"))
            .expect("a dev server URL parses")
            .expect("a set URL names a server");

        // Then it comes back as the URL to load
        assert_eq!(parsed, Url::parse("http://localhost:4173").unwrap());
    }

    #[test]
    fn surrounding_whitespace_is_not_part_of_the_url() {
        // Given a value with surrounding whitespace, as a shell quoting mistake leaves behind
        // When it is parsed
        let parsed = dev_server_url(Some("  http://localhost:4173 "))
            .expect("a padded URL parses")
            .expect("a set URL names a server");

        // Then the URL is read without the padding
        assert_eq!(parsed, Url::parse("http://localhost:4173").unwrap());
    }

    #[test]
    fn a_value_that_is_not_a_url_is_an_error() {
        // Given a value that names no URL
        // When it is parsed
        let error = dev_server_url(Some("not a url")).expect_err("not a URL");

        // Then the error names the variable and the value, rather than defaulting silently
        let message = error.to_string();
        assert!(
            message.contains(DEV_URL_ENV_VAR) && message.contains("not a url"),
            "the error must name the variable and the value; got: {message}"
        );
    }
}
