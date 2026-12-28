//! The Coder REST calls the lifecycle needs: one workspace's detail (its id, its latest build's
//! status and transition, its auto-stop `deadline` and `max_deadline`, its `ttl_ms`), read with the
//! account's session token in the `Coder-Session-Token` header.
//!
//! `GET {url}/api/v2/users/{owner}/workspace/{name}`.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-coder-lifecycle.md

use std::time::Duration;

use async_trait::async_trait;
use tddy_remote_shell_api::api::CoderCredentials;

/// One workspace as the lifecycle reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoderWorkspaceDetail {
    /// The workspace UUID the build / ttl / extend endpoints take.
    pub id: String,
    pub owner: String,
    pub name: String,
    /// `latest_build.status`: `pending`, `starting`, `running`, `stopping`, `stopped`, `failed`, …
    pub build_status: String,
    /// `latest_build.transition`: `start`, `stop`, `delete`.
    pub build_transition: String,
    /// `latest_build.deadline`; `None` when zero / absent (manual shutdown).
    pub deadline_unix_ms: Option<u64>,
    /// `latest_build.max_deadline`; `None` when zero / absent.
    pub max_deadline_unix_ms: Option<u64>,
    /// `ttl_ms`; `None` when auto-stop is off.
    pub ttl_ms: Option<u64>,
}

/// Why a Coder REST call did not answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoderRestError {
    /// 401 / 403: the deployment refused the token or the call, in its own words.
    Rejected(String),
    NotFound(String),
    Unreachable(String),
    /// The deployment answered something this client cannot read.
    Unusable(String),
}

impl std::fmt::Display for CoderRestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Rejected(why) => f.write_str(why),
            Self::NotFound(what) => write!(f, "no such workspace: {what}"),
            Self::Unreachable(why) => write!(f, "the deployment is unreachable: {why}"),
            Self::Unusable(why) => write!(f, "unusable answer: {why}"),
        }
    }
}

impl std::error::Error for CoderRestError {}

/// The Coder REST seam the lifecycle provider is tested through.
#[async_trait]
pub trait CoderWorkspaceApi: Send + Sync {
    async fn workspace(
        &self,
        credentials: &CoderCredentials,
        owner: &str,
        name: &str,
    ) -> Result<CoderWorkspaceDetail, CoderRestError>;

    /// `PUT /api/v2/workspaces/{id}/ttl {ttl_ms}`: auto-stop after `ttl_ms`, or off with `None`
    /// (#host-roster 7/10). Refuses by default: a client that cannot change a schedule.
    async fn put_ttl(
        &self,
        credentials: &CoderCredentials,
        workspace_id: &str,
        ttl_ms: Option<u64>,
    ) -> Result<(), CoderRestError> {
        let _ = (credentials, workspace_id, ttl_ms);
        Err(CoderRestError::Unusable(NO_SCHEDULE_CLIENT.to_string()))
    }

    /// `PUT /api/v2/workspaces/{id}/extend {deadline}`: move the running build's auto-stop
    /// (#host-roster 7/10). Refuses by default, as [`Self::put_ttl`].
    async fn put_extend(
        &self,
        credentials: &CoderCredentials,
        workspace_id: &str,
        deadline_unix_ms: u64,
    ) -> Result<(), CoderRestError> {
        let _ = (credentials, workspace_id, deadline_unix_ms);
        Err(CoderRestError::Unusable(NO_SCHEDULE_CLIENT.to_string()))
    }
}

/// The refusal of a [`CoderWorkspaceApi`] that cannot change a workspace schedule.
pub const NO_SCHEDULE_CLIENT: &str = "this client cannot change a workspace schedule";

/// The reqwest implementation.
#[derive(Debug, Clone)]
pub struct CoderRestClient {
    client: reqwest::Client,
}

impl CoderRestClient {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

/// How long one workspace read may take before it is `Unreachable`.
const WORKSPACE_TIMEOUT: Duration = Duration::from_secs(20);
/// How much of a refusal body an error carries.
const REFUSAL_BODY_LIMIT: usize = 300;

#[async_trait]
impl CoderWorkspaceApi for CoderRestClient {
    /// `GET {url}/api/v2/users/{owner}/workspace/{name}` with the account's session token.
    /// A 401/403 is the deployment refusing the token in its own words; anything else the
    /// lifecycle cannot read names what was seen.
    async fn workspace(
        &self,
        credentials: &CoderCredentials,
        owner: &str,
        name: &str,
    ) -> Result<CoderWorkspaceDetail, CoderRestError> {
        let response = self
            .client
            .get(format!(
                "{}/api/v2/users/{owner}/workspace/{name}",
                credentials.url.trim_end_matches('/')
            ))
            .header("Coder-Session-Token", credentials.token.expose())
            .timeout(WORKSPACE_TIMEOUT)
            .send()
            .await
            .map_err(|error| CoderRestError::Unreachable(error.to_string()))?;
        let status = response.status();
        let body = response
            .text()
            .await
            .unwrap_or_else(|error| format!("(its body could not be read: {error})"));
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            return Err(CoderRestError::Rejected(rejection_message(&body)));
        }
        if status == reqwest::StatusCode::NOT_FOUND {
            return Err(CoderRestError::NotFound(format!("{owner}/{name}")));
        }
        if !status.is_success() {
            return Err(unusable_response(status, &body));
        }
        workspace_detail_of(&body)
    }

    async fn put_ttl(
        &self,
        credentials: &CoderCredentials,
        workspace_id: &str,
        ttl_ms: Option<u64>,
    ) -> Result<(), CoderRestError> {
        let response = self
            .client
            .put(format!(
                "{}/api/v2/workspaces/{workspace_id}/ttl",
                credentials.url.trim_end_matches('/')
            ))
            .header("Coder-Session-Token", credentials.token.expose())
            .timeout(WORKSPACE_TIMEOUT)
            .json(&serde_json::json!({ "ttl_ms": ttl_ms }))
            .send()
            .await
            .map_err(|error| CoderRestError::Unreachable(error.to_string()))?;
        change_outcome(workspace_id, response).await
    }

    async fn put_extend(
        &self,
        credentials: &CoderCredentials,
        workspace_id: &str,
        deadline_unix_ms: u64,
    ) -> Result<(), CoderRestError> {
        let response = self
            .client
            .put(format!(
                "{}/api/v2/workspaces/{workspace_id}/extend",
                credentials.url.trim_end_matches('/')
            ))
            .header("Coder-Session-Token", credentials.token.expose())
            .timeout(WORKSPACE_TIMEOUT)
            .json(&serde_json::json!({
                "deadline": unix_ms_to_rfc3339(deadline_unix_ms)
            }))
            .send()
            .await
            .map_err(|error| CoderRestError::Unreachable(error.to_string()))?;
        change_outcome(workspace_id, response).await
    }
}

/// A schedule change's answer: success is an empty `Ok`; the deployment refusing the change —
/// a 400 (e.g. a deadline beyond the template's max) or a 401/403 — is `Rejected` in its own
/// words, a missing workspace is `NotFound`, any other non-success is `Unusable`, an unreachable
/// deployment was already mapped by the caller.
async fn change_outcome(
    workspace_id: &str,
    response: reqwest::Response,
) -> Result<(), CoderRestError> {
    let status = response.status();
    let body = response
        .text()
        .await
        .unwrap_or_else(|error| format!("(its body could not be read: {error})"));
    if status == reqwest::StatusCode::BAD_REQUEST
        || status == reqwest::StatusCode::UNAUTHORIZED
        || status == reqwest::StatusCode::FORBIDDEN
    {
        return Err(CoderRestError::Rejected(rejection_message(&body)));
    }
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(CoderRestError::NotFound(workspace_id.to_string()));
    }
    if !status.is_success() {
        return Err(unusable_response(status, &body));
    }
    Ok(())
}

/// The error for a status this client cannot read: what the deployment answered, truncated to
/// the body limit an error carries.
fn unusable_response(status: reqwest::StatusCode, body: &str) -> CoderRestError {
    let seen: String = body.trim().chars().take(REFUSAL_BODY_LIMIT).collect();
    CoderRestError::Unusable(if seen.is_empty() {
        status.to_string()
    } else {
        format!("{status}: {seen}")
    })
}

/// The deployment's reason for refusing a token: its JSON `message`, or the body itself.
fn rejection_message(body: &str) -> String {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("message")
                .and_then(|message| message.as_str())
                .map(str::to_string)
        })
        .filter(|message| !message.is_empty())
        .unwrap_or_else(|| body.trim().chars().take(REFUSAL_BODY_LIMIT).collect())
}

/// Read a workspace JSON answer (`codersdk.Workspace`) into its detail.
///
/// `deadline` / `max_deadline` read as `None` when zero or absent (manual shutdown). A
/// missing `latest_build`, a missing field the lifecycle needs, or an unreadable answer is
/// `Unusable`, naming what was seen.
pub fn workspace_detail_of(json: &str) -> Result<CoderWorkspaceDetail, CoderRestError> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|error| {
        CoderRestError::Unusable(format!("unparseable workspace JSON: {error}"))
    })?;
    let seen = || shortened(json);
    let id = string_field(&value, "id", &seen)?;
    let owner = string_field(&value, "owner_name", &seen)?;
    let name = string_field(&value, "name", &seen)?;
    let build = value
        .get("latest_build")
        .filter(|build| build.is_object())
        .ok_or_else(|| CoderRestError::Unusable(format!("missing latest_build: {}", seen())))?;
    let build_status = string_field(build, "status", &seen)?;
    let build_transition = string_field(build, "transition", &seen)?;
    Ok(CoderWorkspaceDetail {
        id,
        owner,
        name,
        build_status,
        build_transition,
        deadline_unix_ms: deadline_field(build, "deadline", &seen)?,
        max_deadline_unix_ms: deadline_field(build, "max_deadline", &seen)?,
        ttl_ms: ttl_of(&value, &seen)?,
    })
}

/// The first characters of what was seen, so an `Unusable` names the answer, not just the field.
fn shortened(json: &str) -> String {
    json.trim().chars().take(REFUSAL_BODY_LIMIT).collect()
}

fn string_field(
    value: &serde_json::Value,
    field: &str,
    seen: &dyn Fn() -> String,
) -> Result<String, CoderRestError> {
    value
        .get(field)
        .and_then(|raw| raw.as_str())
        .map(str::to_string)
        .ok_or_else(|| CoderRestError::Unusable(format!("missing {field}: {}", seen())))
}

/// `ttl_ms`: a number, or `None` when auto-stop is off (`null` / absent).
fn ttl_of(
    value: &serde_json::Value,
    seen: &dyn Fn() -> String,
) -> Result<Option<u64>, CoderRestError> {
    match value.get("ttl_ms") {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(ttl) => ttl
            .as_u64()
            .map(Some)
            .ok_or_else(|| CoderRestError::Unusable(format!("unusable ttl_ms {ttl}: {}", seen()))),
    }
}

/// A build `deadline` / `max_deadline`: `None` when zero (`0001-01-01T00:00:00Z`) or absent
/// (manual shutdown). An unreadable timestamp is `Unusable` rather than a silent manual.
fn deadline_field(
    build: &serde_json::Value,
    field: &str,
    seen: &dyn Fn() -> String,
) -> Result<Option<u64>, CoderRestError> {
    match build.get(field) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(raw) => {
            let text = raw.as_str().ok_or_else(|| {
                CoderRestError::Unusable(format!("unusable {field} {raw}: {}", seen()))
            })?;
            if text.is_empty() {
                return Ok(None);
            }
            let ms = rfc3339_to_unix_ms(text).map_err(|why| {
                CoderRestError::Unusable(format!("unusable {field} {text:?}: {why}"))
            })?;
            Ok(if ms <= 0 { None } else { Some(ms as u64) })
        }
    }
}

/// RFC3339 (`YYYY-MM-DDTHH:MM:SS[.frac][Z|±HH:MM]`) to unix milliseconds, without a datetime
/// crate — the build deadlines are the only timestamps this client reads. Days via Howard
/// Hinnant's days-from-civil, so no table of month lengths or leap years.
fn rfc3339_to_unix_ms(text: &str) -> Result<i64, String> {
    let err = |what: &str| format!("{what} in {text:?}");
    let (date, time) = text
        .split_once('T')
        .or_else(|| text.split_once('t'))
        .ok_or_else(|| err("no 'T' separator"))?;
    let (year, month, day) = date_of(date).map_err(|what| err(&what))?;
    let (clock, offset_secs) = match time.strip_suffix('Z').or_else(|| time.strip_suffix('z')) {
        Some(clock) => (clock, 0),
        // The date is already split off, so the first `+` / `-` left is the zone's sign.
        None => {
            let at = time
                .find('+')
                .or_else(|| time.find('-'))
                .ok_or_else(|| err("no timezone"))?;
            let (clock, zone) = time.split_at(at);
            (clock, offset_of(zone)?)
        }
    };
    let (hour, minute, second, frac_ms) = clock_of(clock).map_err(|what| err(&what))?;
    let days = days_from_civil(year, month, day);
    Ok((days * 86_400 + hour * 3600 + minute * 60 + second - offset_secs) * 1000 + frac_ms)
}

/// The `YYYY-MM-DD` half of a timestamp.
fn date_of(date: &str) -> Result<(i64, i64, i64), String> {
    let mut parts = date.split('-');
    let (year, month, day) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(year), Some(month), Some(day), None) => (
            year.parse::<i64>()
                .map_err(|_| "the year is not a number".to_string())?,
            month
                .parse::<i64>()
                .map_err(|_| "the month is not a number".to_string())?,
            day.parse::<i64>()
                .map_err(|_| "the day is not a number".to_string())?,
        ),
        _ => return Err("the date is not YYYY-MM-DD".to_string()),
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err("the date is out of range".to_string());
    }
    Ok((year, month, day))
}

/// The `HH:MM:SS[.frac]` half of a timestamp, as `(hour, minute, second, frac_ms)`.
fn clock_of(clock: &str) -> Result<(i64, i64, i64, i64), String> {
    let (hms, frac_ms) = match clock.split_once('.') {
        Some((hms, frac)) => {
            if frac.is_empty() || !frac.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err("the fractional seconds are not digits".to_string());
            }
            // Millisecond precision; extra digits truncate rather than round.
            let mut ms = frac.to_string();
            ms.truncate(3);
            while ms.len() < 3 {
                ms.push('0');
            }
            (
                hms,
                ms.parse::<i64>()
                    .map_err(|_| "the fractional seconds are not digits".to_string())?,
            )
        }
        None => (clock, 0),
    };
    let mut parts = hms.split(':');
    let (hour, minute, second) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(hour), Some(minute), Some(second), None) => (
            hour.parse::<i64>()
                .map_err(|_| "the hour is not a number".to_string())?,
            minute
                .parse::<i64>()
                .map_err(|_| "the minute is not a number".to_string())?,
            second
                .parse::<i64>()
                .map_err(|_| "the second is not a number".to_string())?,
        ),
        _ => return Err("the time is not HH:MM:SS".to_string()),
    };
    if hour > 23 || minute > 59 || second > 60 {
        return Err("the time is out of range".to_string());
    }
    Ok((hour, minute, second, frac_ms))
}

/// Days since the unix epoch for a civil date (Howard Hinnant's days-from-civil).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = (month + 9) % 12;
    let day_of_year = (153 * month_prime + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146097 + day_of_era - 719468
}

/// Unix milliseconds as the RFC3339 UTC string Coder reads a build deadline as
/// (`YYYY-MM-DDTHH:MM:SS[.mmm]Z`) — the inverse of [`rfc3339_to_unix_ms`]'s read, by the same
/// no-datetime-crate approach: civil-from-days is days-from-civil's inverse.
fn unix_ms_to_rfc3339(unix_ms: u64) -> String {
    let secs = (unix_ms / 1000) as i64;
    let millis = (unix_ms % 1000) as i64;
    let days = secs.div_euclid(86_400);
    let second_of_day = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let (hour, minute, second) = (
        second_of_day / 3600,
        (second_of_day % 3600) / 60,
        second_of_day % 60,
    );
    let clock = format!("{hour:02}:{minute:02}:{second:02}");
    if millis == 0 {
        format!("{year:04}-{month:02}-{day:02}T{clock}Z")
    } else {
        format!("{year:04}-{month:02}-{day:02}T{clock}.{millis:03}Z")
    }
}

/// The civil date of a count of days since the unix epoch (Howard Hinnant's civil-from-days).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    (year + i64::from(month <= 2), month, day)
}

/// A `±HH:MM` zone suffix to seconds east of UTC.
fn offset_of(zone: &str) -> Result<i64, String> {
    let sign = match zone.as_bytes().first() {
        Some(b'+') => 1,
        Some(b'-') => -1,
        _ => return Err(format!("bad timezone in {zone:?}")),
    };
    let mut parts = zone[1..].split(':');
    let (hours, minutes) = match (parts.next(), parts.next(), parts.next()) {
        (Some(hours), Some(minutes), None) => (
            hours
                .parse::<i64>()
                .map_err(|_| format!("bad timezone hour in {zone:?}"))?,
            minutes
                .parse::<i64>()
                .map_err(|_| format!("bad timezone minute in {zone:?}"))?,
        ),
        _ => return Err(format!("the timezone is not ±HH:MM in {zone:?}")),
    };
    if hours > 23 || minutes > 59 {
        return Err(format!("bad timezone in {zone:?}"));
    }
    Ok(sign * (hours * 3600 + minutes * 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNNING_WITH_DEADLINE: &str = r#"{
        "id": "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88",
        "owner_name": "ada",
        "name": "devbox",
        "ttl_ms": 28800000,
        "latest_build": {
            "status": "running",
            "transition": "start",
            "deadline": "2026-12-04T18:30:00Z",
            "max_deadline": "2026-12-05T02:30:00Z"
        }
    }"#;

    const STOPPED_MANUAL_SHUTDOWN: &str = r#"{
        "id": "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88",
        "owner_name": "ada",
        "name": "devbox",
        "ttl_ms": null,
        "latest_build": {
            "status": "stopped",
            "transition": "stop",
            "deadline": "0001-01-01T00:00:00Z",
            "max_deadline": "0001-01-01T00:00:00Z"
        }
    }"#;

    #[test]
    fn a_running_workspace_answer_carries_its_id_build_deadline_and_ttl() {
        // When
        let detail = workspace_detail_of(RUNNING_WITH_DEADLINE).expect("a readable answer");

        // Then
        assert_eq!(
            detail,
            CoderWorkspaceDetail {
                id: "0f7e2b8c-1b7a-4b6e-9a11-3c2d1e0f9a88".to_string(),
                owner: "ada".to_string(),
                name: "devbox".to_string(),
                build_status: "running".to_string(),
                build_transition: "start".to_string(),
                deadline_unix_ms: Some(1_796_409_000_000),
                max_deadline_unix_ms: Some(1_796_437_800_000),
                ttl_ms: Some(28_800_000),
            }
        );
    }

    #[test]
    fn a_zero_deadline_and_a_null_ttl_read_as_none() {
        // When
        let detail = workspace_detail_of(STOPPED_MANUAL_SHUTDOWN).expect("a readable answer");

        // Then
        assert_eq!(detail.deadline_unix_ms, None);
        assert_eq!(detail.max_deadline_unix_ms, None);
        assert_eq!(detail.ttl_ms, None);
    }

    #[test]
    fn an_answer_without_a_latest_build_is_unusable() {
        // When
        let refused = workspace_detail_of(r#"{"id": "x", "owner_name": "ada", "name": "devbox"}"#);

        // Then
        assert!(
            matches!(refused, Err(CoderRestError::Unusable(_))),
            "got {refused:?}"
        );
    }

    #[test]
    fn a_rfc3339_deadline_survives_a_round_trip_through_its_millisecond_encoding() {
        // Given
        let deadline = "2026-12-04T18:30:00.500Z";

        // When
        let encoded = unix_ms_to_rfc3339(rfc3339_to_unix_ms(deadline).expect("a deadline") as u64);

        // Then
        assert_eq!(encoded, deadline);
    }

    #[test]
    fn a_whole_second_deadline_is_encoded_without_a_fraction() {
        // Given
        let deadline = "2026-12-04T18:30:00Z";

        // When
        let encoded = unix_ms_to_rfc3339(rfc3339_to_unix_ms(deadline).expect("a deadline") as u64);

        // Then
        assert_eq!(encoded, deadline);
    }
}
