//! [`ParsedGoalReports`]: the [`GoalReports`] port over this crate's parsers.

use tddy_workflow_recipes_api::api::goal_reports::{GoalReports, RefactorReport};

use crate::parser::{parse_evaluate_response, parse_refactor_response};

/// The goal reports, read as `tddy-tools submit` writes them.
pub struct ParsedGoalReports;

impl GoalReports for ParsedGoalReports {
    fn refactor_report(&self, output: &str) -> Option<RefactorReport> {
        let parsed = parse_refactor_response(output).ok()?;
        Some(RefactorReport {
            summary: parsed.summary,
            tasks_completed: parsed.tasks_completed,
            tests_passing: parsed.tests_passing,
        })
    }

    fn evaluation_summary(&self, report: &str) -> Option<String> {
        parse_evaluate_response(report)
            .ok()
            .map(|parsed| parsed.summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refactor_output_is_read() {
        // Given
        let output =
            r#"{"goal":"refactor","summary":"split","tasks_completed":2,"tests_passing":true}"#;

        // When
        let report = ParsedGoalReports.refactor_report(output);

        // Then
        assert_eq!(
            report,
            Some(RefactorReport {
                summary: "split".to_string(),
                tasks_completed: 2,
                tests_passing: true,
            })
        );
    }

    #[test]
    fn an_evaluation_report_is_read() {
        // Given
        let report = r#"{"goal":"evaluate-changes","summary":"sound","risk_level":"low"}"#;

        // When
        let summary = ParsedGoalReports.evaluation_summary(report);

        // Then
        assert_eq!(summary, Some("sound".to_string()));
    }

    #[test]
    fn text_that_is_neither_report_answers_nothing() {
        // Given
        let text = "# Evaluation";

        // When / Then
        assert_eq!(ParsedGoalReports.refactor_report(text), None);
        assert_eq!(ParsedGoalReports.evaluation_summary(text), None);
    }
}
