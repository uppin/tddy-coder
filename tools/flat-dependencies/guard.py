#!/usr/bin/env python3
"""Flat-dependency architecture guard for tddy-coder.

Reads `bazel query --output=streamed_jsonproto` edges alongside `crates.json`,
`allowlist.json`, and workspace line counts. Python 3.9+ standard library only.
See docs/dev/guides/flat-dependencies.md.
"""
from __future__ import annotations

import sys
from pathlib import Path
from typing import Any, Dict, Iterable, List, Optional, Tuple


def classify_target(
    label: str,
    rule_class: Optional[str],
    crates_config: Dict[str, Any],
) -> str:
    """Return the flat-dependency class of a Bazel target label."""
    # TODO(flat-dependencies-policy): implement target classification
    raise NotImplementedError("TODO(flat-dependencies-policy): implement classify_target")


def parse_streamed_jsonproto(lines: Iterable[str]) -> List[Dict[str, Any]]:
    """Parse newline-delimited JSON objects emitted by `bazel query --output=streamed_jsonproto`."""
    # TODO(flat-dependencies-policy): implement streamed_jsonproto parser
    raise NotImplementedError("TODO(flat-dependencies-policy): implement parse_streamed_jsonproto")


def check_crate_coverage(
    workspace_members: Iterable[Tuple[str, str]],
    crates_config: Dict[str, Any],
) -> List[str]:
    """Verify every workspace crate in Cargo.toml is classified in crates.json (and none stale)."""
    # TODO(flat-dependencies-policy): implement crate coverage check
    raise NotImplementedError("TODO(flat-dependencies-policy): implement check_crate_coverage")


def check_graph_edges(
    rules: Iterable[Dict[str, Any]],
    crates_config: Dict[str, Any],
    allowlist_config: Dict[str, Any],
    off_bazel_cargo_edges: Optional[Dict[str, List[str]]] = None,
) -> List[str]:
    """Check all Bazel target edges against class rules and the shrink-only allowlist.

    Returns a list of human-readable error strings (empty when the graph passes).
    Fails on any unallowlisted forbidden edge AND on any stale allowlist entry.
    """
    # TODO(flat-dependencies-policy): implement graph edge enforcement
    raise NotImplementedError("TODO(flat-dependencies-policy): implement check_graph_edges")


def check_allowlist_shrink_only(
    base_allowlist: Dict[str, Any],
    current_allowlist: Dict[str, Any],
) -> List[str]:
    """Verify current_allowlist adds no edge violation and raises or adds no size cap."""
    # TODO(flat-dependencies-policy): implement shrink-only diff check
    raise NotImplementedError("TODO(flat-dependencies-policy): implement check_allowlist_shrink_only")


def count_package_lines(package_dir: Path) -> Tuple[int, int]:
    """Return `(production_lines, test_lines)` for a Rust package directory."""
    # TODO(flat-dependencies-policy): implement production vs test line counter
    raise NotImplementedError("TODO(flat-dependencies-policy): implement count_package_lines")


def check_size_caps(
    measured_lines: Dict[str, Tuple[int, int]],
    allowlist_config: Dict[str, Any],
) -> List[str]:
    """Enforce the 10,000-line production and test caps (plus frozen shrink-only ceilings)."""
    # TODO(flat-dependencies-policy): implement size-cap enforcement
    raise NotImplementedError("TODO(flat-dependencies-policy): implement check_size_caps")


def main(argv: Optional[List[str]] = None) -> int:
    """CLI entrypoint for scripts/flat-dependencies-check.sh."""
    # TODO(flat-dependencies-policy): implement CLI entrypoint
    raise NotImplementedError("TODO(flat-dependencies-policy): implement main")


if __name__ == "__main__":
    sys.exit(main())
