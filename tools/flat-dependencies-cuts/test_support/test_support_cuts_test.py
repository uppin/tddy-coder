"""Pin test for Split PR 1: tests and test kits follow the flat-dependency policy.

Checks all 12 forbidden ("no row may hold") test-support and test-kit edges across
Cargo.toml and Bazel rules (via genquery :test_support_rules). Python 3.9+ stdlib only.

Run with:
    bazel test //tools/flat-dependencies-cuts/test_support:test_support_cuts_test
"""

from __future__ import annotations

import json
import os
import re
import unittest
from pathlib import Path


def repo_root() -> Path:
    cargo_toml = os.environ.get("WORKSPACE_CARGO_TOML")
    if cargo_toml:
        return Path(cargo_toml).resolve().parent
    return Path(__file__).resolve().parents[3]


def cargo_dep_sections(crate: str, target: str) -> list[str]:
    """Return every Cargo.toml section of `crate` that declares `target`."""
    path = repo_root() / "packages" / crate / "Cargo.toml"
    if not path.exists():
        # If the crate was deleted (e.g. emptied tddy-test-hosts after operator consent), it has no deps.
        return []
    section = None
    found: list[str] = []
    dep_re = re.compile(r"^" + re.escape(target) + r"\s*=")
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("["):
            section = line.strip("[]").strip()
            continue
        if section and dep_re.match(line):
            found.append(section)
    return found


def is_prod_cargo_section(section: str) -> bool:
    """True for [dependencies], [build-dependencies], and their target.* forms (not dev-dependencies)."""
    if "dev-dependencies" in section:
        return False
    return section == "dependencies" or section == "build-dependencies" or section.endswith(".dependencies") or section.endswith(".build-dependencies")


def load_bazel_edges() -> dict[tuple[str, str], list[tuple[str, str, str]]]:
    """Map (from_crate, to_crate) -> list of (kind, rule_name, input_label)."""
    rules_path = os.environ.get("RULES")
    if not rules_path:
        return {}
    edges: dict[tuple[str, str], list[tuple[str, str, str]]] = {}
    for raw in Path(rules_path).read_text(encoding="utf-8").splitlines():
        if not raw.strip():
            continue
        rec = json.loads(raw)
        if rec.get("type") != "RULE":
            continue
        rule = rec["rule"]
        name = rule["name"]
        if not name.startswith("//packages/"):
            continue
        fc = name[len("//packages/"):].split(":", 1)[0]
        if fc.endswith("/api"):
            fc = fc[:-4]
        is_testonly = any(a.get("name") == "testonly" and a.get("booleanValue") for a in rule.get("attribute", []))
        kind = "T" if (rule["ruleClass"].endswith("_test") or is_testonly) else "P"
        for inp in rule.get("ruleInput", []):
            if not inp.startswith("//packages/"):
                continue
            tc = inp[len("//packages/"):].split(":", 1)[0]
            if tc.endswith("/api"):
                tc = tc[:-4]
            if tc == fc:
                continue
            edges.setdefault((fc, tc), []).append((kind, name, inp))
    return edges


class TestSupportCutsPin(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.bazel_edges = load_bazel_edges()

    def assert_edge_cut(self, frm: str, to: str, *, prod_only: bool) -> None:
        problems: list[str] = []
        sections = cargo_dep_sections(frm, to)
        bad_sections = [s for s in sections if (is_prod_cargo_section(s) if prod_only else True)]
        if bad_sections:
            problems.append(f"Cargo.toml of {frm} still names {to} in section(s): {', '.join(bad_sections)}")

        bz = self.bazel_edges.get((frm, to), [])
        bad_bz = [(k, r, inp) for (k, r, inp) in bz if (k == "P" if prod_only else True)]
        if bad_bz:
            sample = "; ".join(f"{r} -> {inp} ({k})" for k, r, inp in bad_bz[:4])
            problems.append(f"Bazel BUILD.bazel of {frm} still has edge to {to}: {sample}")

        if problems:
            self.fail(f"Forbidden edge {frm} -> {to} is not cut:\n  - " + "\n  - ".join(problems))

    # 1-4. tddy-testing-commons (library_for_tests) must not depend on deep modules
    def test_01_tddy_testing_commons_does_not_depend_on_tddy_core(self) -> None:
        self.assert_edge_cut("tddy-testing-commons", "tddy-core", prod_only=False)

    def test_02_tddy_testing_commons_does_not_depend_on_tddy_git_exec(self) -> None:
        self.assert_edge_cut("tddy-testing-commons", "tddy-git-exec", prod_only=False)

    def test_03_tddy_testing_commons_does_not_depend_on_tddy_task(self) -> None:
        self.assert_edge_cut("tddy-testing-commons", "tddy-task", prod_only=False)

    def test_04_tddy_testing_commons_does_not_depend_on_tddy_sandbox(self) -> None:
        self.assert_edge_cut("tddy-testing-commons", "tddy-sandbox", prod_only=False)

    # 5. tddy-test-hosts (library_for_tests) must not depend on tddy-actions (deep_module)
    def test_05_tddy_test_hosts_does_not_depend_on_tddy_actions(self) -> None:
        self.assert_edge_cut("tddy-test-hosts", "tddy-actions", prod_only=False)

    # 6. tddy-acp-stub (library_for_tests) must not depend on tddy-fs (deep_module)
    def test_06_tddy_acp_stub_does_not_depend_on_tddy_fs(self) -> None:
        self.assert_edge_cut("tddy-acp-stub", "tddy-fs", prod_only=False)

    # 7. tddy-session-lifecycle (deep_module) must not depend on tddy-test-hosts (library_for_tests) in production
    def test_07_tddy_session_lifecycle_does_not_depend_on_tddy_test_hosts_in_production(self) -> None:
        self.assert_edge_cut("tddy-session-lifecycle", "tddy-test-hosts", prod_only=True)

    # 8. tddy-model-registry (deep_module) must not depend on tddy-daemon (wiring)
    def test_08_tddy_model_registry_does_not_depend_on_tddy_daemon(self) -> None:
        self.assert_edge_cut("tddy-model-registry", "tddy-daemon", prod_only=False)

    # 9. tddy-daemon-rpc (deep_module) must not depend on tddy-room-testkit (wiring_tests_only)
    def test_09_tddy_daemon_rpc_does_not_depend_on_tddy_room_testkit(self) -> None:
        self.assert_edge_cut("tddy-daemon-rpc", "tddy-room-testkit", prod_only=False)

    # 10. tddy-sandbox-darwin (deep_module) must not depend on tddy-sandbox-testkit (wiring_tests_only)
    def test_10_tddy_sandbox_darwin_does_not_depend_on_tddy_sandbox_testkit(self) -> None:
        self.assert_edge_cut("tddy-sandbox-darwin", "tddy-sandbox-testkit", prod_only=False)

    # 11. tddy-vm (deep_module) must not depend on tddy-vm-testkit (wiring_tests_only)
    def test_11_tddy_vm_does_not_depend_on_tddy_vm_testkit(self) -> None:
        self.assert_edge_cut("tddy-vm", "tddy-vm-testkit", prod_only=False)

    # 12. tddy-connectrpc (library) must not depend on tddy-service (deep_module)
    def test_12_tddy_connectrpc_does_not_depend_on_tddy_service(self) -> None:
        self.assert_edge_cut("tddy-connectrpc", "tddy-service", prod_only=False)


if __name__ == "__main__":
    unittest.main()
