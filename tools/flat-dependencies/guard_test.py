"""The flat-dependency guard: the repository against docs/dev/guides/flat-dependencies.md, and the rule on
small graphs. Ported from tinker-studio `tools/flat-dependencies/guard_test.py`. Python 3.9+ standard library only.
"""

from __future__ import annotations

import json
import os
import sys
import unittest
from pathlib import Path

HERE = Path(os.path.abspath(__file__)).parent
sys.path.insert(0, str(HERE))

import guard  # noqa: E402
from guard import DEEP, FOR_TESTS, INTERFACE, LEAF, PRODUCTION, TEST_ONLY, WIRING, Allowed  # noqa: E402

# The lock of the allowlist: the rows of tools/flat-dependencies/allowlist.json, each with its number. A change that
# cuts an edge deletes its line here and its row there, in the same commit. Nobody adds a line: a pull request that
# does is refused in review, unless the operator permitted the edge. The number of a deleted line is never used again.
MAY_STAY = {
    ("P1", "tddy-accounts", "tddy-credentials"),
    ("P2", "tddy-accounts", "tddy-service"),
    ("P3", "tddy-accounts", "tddy-ssh-key"),
    ("P4", "tddy-acp", "tddy-core"),
    ("P5", "tddy-acp", "tddy-discovery"),
    ("P6", "tddy-agent-backend", "tddy-toolcall"),
    ("P7", "tddy-agent-launch", "tddy-accounts"),
    ("P8", "tddy-agent-launch", "tddy-cli-sessions"),
    ("P9", "tddy-agent-launch", "tddy-coding-agent-specs"),
    ("P10", "tddy-agent-launch", "tddy-core"),
    ("P11", "tddy-agent-launch", "tddy-credentials"),
    ("P12", "tddy-agent-launch", "tddy-daemon-auth"),
    ("P13", "tddy-agent-launch", "tddy-daemon-kernel"),
    ("P14", "tddy-agent-launch", "tddy-daemon-sandbox"),
    ("P15", "tddy-agent-launch", "tddy-discovery"),
    ("P16", "tddy-agent-launch", "tddy-git"),
    ("P17", "tddy-agent-launch", "tddy-github"),
    ("P18", "tddy-agent-launch", "tddy-host-roster"),
    ("P19", "tddy-agent-launch", "tddy-host-service"),
    ("P20", "tddy-agent-launch", "tddy-projects"),
    ("P21", "tddy-agent-launch", "tddy-remote-shell"),
    ("P22", "tddy-agent-launch", "tddy-sandbox-recipes"),
    ("P23", "tddy-agent-launch", "tddy-sandbox-runner"),
    ("P24", "tddy-agent-launch", "tddy-semantic-index"),
    ("P25", "tddy-agent-launch", "tddy-service"),
    ("P26", "tddy-agent-launch", "tddy-session-activity"),
    ("P27", "tddy-agent-launch", "tddy-session-agents"),
    ("P28", "tddy-agent-launch", "tddy-session-files"),
    ("P29", "tddy-agent-launch", "tddy-session-split"),
    ("P30", "tddy-agent-launch", "tddy-spawn"),
    ("P31", "tddy-agent-launch", "tddy-ssh-key"),
    ("P32", "tddy-agent-launch", "tddy-subagent-worktree"),
    ("P33", "tddy-agent-launch", "tddy-terminal-rpc"),
    ("P34", "tddy-agent-launch", "tddy-tool-engine"),
    ("P35", "tddy-agent-launch", "tddy-work-queue"),
    ("P36", "tddy-agent-launch", "tddy-workflow-recipes"),
    ("P37", "tddy-agent-launch", "tddy-worktree-service"),
    ("P38", "tddy-app-debug", "tddy-core"),
    ("P39", "tddy-app-debug", "tddy-daemon-auth"),
    ("P40", "tddy-app-debug", "tddy-daemon-kernel"),
    ("P41", "tddy-app-debug", "tddy-github"),
    ("P42", "tddy-app-debug", "tddy-projects"),
    ("P43", "tddy-app-debug", "tddy-service"),
    ("P44", "tddy-bsp", "tddy-build"),
    ("P45", "tddy-bsp", "tddy-build-buildroot"),
    ("P46", "tddy-bsp", "tddy-build-docker"),
    ("P47", "tddy-bsp", "tddy-build-qemu"),
    ("P48", "tddy-bsp", "tddy-build-rust"),
    ("P49", "tddy-bsp", "tddy-build-typescript"),
    ("P50", "tddy-bsp", "tddy-core"),
    ("P51", "tddy-bsp", "tddy-daemon-sandbox"),
    ("P52", "tddy-bsp", "tddy-service"),
    ("P53", "tddy-bsp", "tddy-session-catalog"),
    ("P54", "tddy-build-buildroot", "tddy-build"),
    ("P55", "tddy-build-docker", "tddy-build"),
    ("P56", "tddy-build-qemu", "tddy-build"),
    ("P57", "tddy-build-rust", "tddy-build"),
    ("P58", "tddy-build-typescript", "tddy-build"),
    ("P59", "tddy-cli-sessions", "tddy-core"),
    ("P60", "tddy-cli-sessions", "tddy-daemon-kernel"),
    ("P61", "tddy-cli-sessions", "tddy-daemon-sandbox"),
    ("P62", "tddy-cli-sessions", "tddy-remote-shell"),
    ("P63", "tddy-cli-sessions", "tddy-service"),
    ("P64", "tddy-cli-sessions", "tddy-session-activity"),
    ("P65", "tddy-cli-sessions", "tddy-spawn"),
    ("P66", "tddy-cli-sessions", "tddy-terminal-rpc"),
    ("P67", "tddy-code-restructuring", "tddy-lsp"),
    ("P68", "tddy-coder", "tddy-acp"),
    ("P69", "tddy-coder", "tddy-bsp"),
    ("P70", "tddy-coder", "tddy-build"),
    ("P71", "tddy-coder", "tddy-build-buildroot"),
    ("P72", "tddy-coder", "tddy-build-docker"),
    ("P73", "tddy-coder", "tddy-build-qemu"),
    ("P74", "tddy-coder", "tddy-build-rust"),
    ("P75", "tddy-coder", "tddy-build-typescript"),
    ("P76", "tddy-coder", "tddy-coding-agent-specs"),
    ("P77", "tddy-coder", "tddy-core"),
    ("P78", "tddy-coder", "tddy-discovery"),
    ("P79", "tddy-coder", "tddy-github"),
    ("P80", "tddy-coder", "tddy-service"),
    ("P81", "tddy-coder", "tddy-session-catalog"),
    ("P82", "tddy-coder", "tddy-terminal-rpc"),
    ("P83", "tddy-coder", "tddy-tool-engine"),
    ("P84", "tddy-coder", "tddy-tui"),
    ("P85", "tddy-coder", "tddy-workflow-recipes"),
    ("P86", "tddy-coding-agent-specs", "tddy-agent-backend"),
    ("P87", "tddy-coding-subagent", "tddy-agent-backend"),
    ("P88", "tddy-coding-subagent", "tddy-coding-agent-specs"),
    ("P89", "tddy-coding-subagent", "tddy-discovery"),
    ("P90", "tddy-core", "tddy-agent-backend"),
    ("P91", "tddy-core", "tddy-agent-skills"),
    ("P92", "tddy-core", "tddy-changeset"),
    ("P93", "tddy-core", "tddy-git"),
    ("P94", "tddy-core", "tddy-presenter"),
    ("P95", "tddy-core", "tddy-session-actions"),
    ("P96", "tddy-core", "tddy-session-worktree"),
    ("P97", "tddy-core", "tddy-toolcall"),
    ("P98", "tddy-core", "tddy-workflow-engine"),
    ("P99", "tddy-credential-sync", "tddy-credentials"),
    ("P100", "tddy-daemon-auth", "tddy-core"),
    ("P101", "tddy-daemon-auth", "tddy-credentials"),
    ("P102", "tddy-daemon-auth", "tddy-daemon-kernel"),
    ("P103", "tddy-daemon-auth", "tddy-github"),
    ("P104", "tddy-daemon-auth", "tddy-service"),
    ("P105", "tddy-daemon-kernel", "tddy-accounts"),
    ("P106", "tddy-daemon-kernel", "tddy-core"),
    ("P107", "tddy-daemon-kernel", "tddy-discovery"),
    ("P108", "tddy-daemon-kernel", "tddy-github"),
    ("P109", "tddy-daemon-kernel", "tddy-service"),
    ("P110", "tddy-daemon-kernel", "tddy-ssh-key"),
    ("P111", "tddy-daemon-livekit", "tddy-accounts"),
    ("P112", "tddy-daemon-livekit", "tddy-core"),
    ("P113", "tddy-daemon-livekit", "tddy-credential-sync"),
    ("P114", "tddy-daemon-livekit", "tddy-daemon-kernel"),
    ("P115", "tddy-daemon-livekit", "tddy-daemon-sandbox"),
    ("P116", "tddy-daemon-livekit", "tddy-host-service"),
    ("P117", "tddy-daemon-livekit", "tddy-livekit"),
    ("P118", "tddy-daemon-livekit", "tddy-service"),
    ("P119", "tddy-daemon-livekit", "tddy-session-activity"),
    ("P120", "tddy-daemon-livekit", "tddy-worktree-service"),
    ("P121", "tddy-daemon-rpc", "tddy-accounts"),
    ("P122", "tddy-daemon-rpc", "tddy-agent-launch"),
    ("P123", "tddy-daemon-rpc", "tddy-app-debug"),
    ("P124", "tddy-daemon-rpc", "tddy-automations"),
    ("P125", "tddy-daemon-rpc", "tddy-code-restructuring"),
    ("P126", "tddy-daemon-rpc", "tddy-coding-agent-specs"),
    ("P127", "tddy-daemon-rpc", "tddy-coding-subagent"),
    ("P128", "tddy-daemon-rpc", "tddy-core"),
    ("P129", "tddy-daemon-rpc", "tddy-credentials"),
    ("P130", "tddy-daemon-rpc", "tddy-daemon-auth"),
    ("P131", "tddy-daemon-rpc", "tddy-daemon-kernel"),
    ("P132", "tddy-daemon-rpc", "tddy-daemon-sandbox"),
    ("P133", "tddy-daemon-rpc", "tddy-discovery"),
    ("P134", "tddy-daemon-rpc", "tddy-git"),
    ("P135", "tddy-daemon-rpc", "tddy-github"),
    ("P136", "tddy-daemon-rpc", "tddy-github-inbox"),
    ("P137", "tddy-daemon-rpc", "tddy-host-roster"),
    ("P138", "tddy-daemon-rpc", "tddy-host-service"),
    ("P139", "tddy-daemon-rpc", "tddy-index-daemon"),
    ("P140", "tddy-daemon-rpc", "tddy-metrics-store"),
    ("P141", "tddy-daemon-rpc", "tddy-model-registry"),
    ("P142", "tddy-daemon-rpc", "tddy-projects"),
    ("P143", "tddy-daemon-rpc", "tddy-service"),
    ("P144", "tddy-daemon-rpc", "tddy-session-activity"),
    ("P145", "tddy-daemon-rpc", "tddy-session-files"),
    ("P146", "tddy-daemon-rpc", "tddy-session-lifecycle"),
    ("P147", "tddy-daemon-rpc", "tddy-session-tool-client"),
    ("P148", "tddy-daemon-rpc", "tddy-spawn"),
    ("P149", "tddy-daemon-rpc", "tddy-ssh-key"),
    ("P150", "tddy-daemon-rpc", "tddy-terminal-rpc"),
    ("P151", "tddy-daemon-rpc", "tddy-tool-engine"),
    ("P152", "tddy-daemon-rpc", "tddy-work-queue"),
    ("P153", "tddy-daemon-rpc", "tddy-worktree-service"),
    ("P154", "tddy-daemon-sandbox", "tddy-build"),
    ("P155", "tddy-daemon-sandbox", "tddy-core"),
    ("P156", "tddy-daemon-sandbox", "tddy-daemon-kernel"),
    ("P157", "tddy-daemon-sandbox", "tddy-sandbox-cgroups"),
    ("P158", "tddy-daemon-sandbox", "tddy-sandbox-darwin"),
    ("P159", "tddy-daemon-sandbox", "tddy-sandbox-qemu"),
    ("P160", "tddy-daemon-sandbox", "tddy-sandbox-recipes"),
    ("P161", "tddy-daemon-sandbox", "tddy-sandbox-runner"),
    ("P162", "tddy-daemon-sandbox", "tddy-service"),
    ("P163", "tddy-daemon-sandbox", "tddy-subagent-worktree"),
    ("P164", "tddy-daemon-sandbox", "tddy-tool-engine"),
    ("P165", "tddy-demo-vm-service", "tddy-core"),
    ("P166", "tddy-demo-vm-service", "tddy-daemon-kernel"),
    ("P167", "tddy-demo-vm-service", "tddy-service"),
    ("P168", "tddy-demo-vm-service", "tddy-session-activity"),
    ("P169", "tddy-demo-vm-service", "tddy-vm"),
    ("P170", "tddy-demo-vm-service", "tddy-workflow-recipes"),
    ("P171", "tddy-discovery", "tddy-agent-backend"),
    ("P172", "tddy-discovery", "tddy-core"),
    ("P173", "tddy-discovery", "tddy-service"),
    ("P174", "tddy-discovery", "tddy-session-tool-client"),
    ("P175", "tddy-discovery", "tddy-subagent-worktree"),
    ("P176", "tddy-git", "tddy-remote-shell"),
    ("P177", "tddy-github", "tddy-core"),
    ("P178", "tddy-github", "tddy-credentials"),
    ("P179", "tddy-github", "tddy-service"),
    ("P180", "tddy-github-inbox", "tddy-github"),
    ("P181", "tddy-host-roster", "tddy-core"),
    ("P182", "tddy-host-roster", "tddy-daemon-kernel"),
    ("P183", "tddy-host-roster", "tddy-host-service"),
    ("P184", "tddy-host-roster", "tddy-remote-shell"),
    ("P185", "tddy-host-roster", "tddy-service"),
    ("P186", "tddy-host-roster", "tddy-session-activity"),
    ("P187", "tddy-host-roster", "tddy-worktree-service"),
    ("P188", "tddy-host-service", "tddy-accounts"),
    ("P189", "tddy-host-service", "tddy-core"),
    ("P190", "tddy-host-service", "tddy-daemon-kernel"),
    ("P191", "tddy-host-service", "tddy-remote-shell"),
    ("P192", "tddy-host-service", "tddy-service"),
    ("P193", "tddy-host-service", "tddy-spawn"),
    ("P194", "tddy-host-service", "tddy-ssh-key"),
    ("P195", "tddy-host-service", "tddy-worktree-service"),
    ("P196", "tddy-index-daemon", "tddy-code-analysis"),
    ("P197", "tddy-index-daemon", "tddy-code-restructuring"),
    ("P198", "tddy-index-daemon", "tddy-core"),
    ("P199", "tddy-index-daemon", "tddy-lsp"),
    ("P200", "tddy-index-daemon", "tddy-service"),
    ("P201", "tddy-index-daemon", "tddy-zed-extensions"),
    ("P202", "tddy-ios-emulator", "tddy-screenshare"),
    ("P203", "tddy-livekit", "tddy-changeset"),
    ("P204", "tddy-livekit", "tddy-service"),
    ("P205", "tddy-lsp-executor", "tddy-build"),
    ("P206", "tddy-lsp-executor", "tddy-core"),
    ("P207", "tddy-lsp-executor", "tddy-index-daemon"),
    ("P208", "tddy-lsp-executor", "tddy-lsp"),
    ("P209", "tddy-model-registry", "tddy-acp"),
    ("P210", "tddy-model-registry", "tddy-daemon-kernel"),
    ("P211", "tddy-model-registry", "tddy-discovery"),
    ("P212", "tddy-model-registry", "tddy-service"),
    ("P213", "tddy-model-registry", "tddy-tool-engine"),
    ("P214", "tddy-presenter", "tddy-agent-backend"),
    ("P215", "tddy-presenter", "tddy-agent-skills"),
    ("P216", "tddy-presenter", "tddy-changeset"),
    ("P217", "tddy-presenter", "tddy-session-worktree"),
    ("P218", "tddy-presenter", "tddy-toolcall"),
    ("P219", "tddy-presenter", "tddy-workflow-engine"),
    ("P220", "tddy-projects", "tddy-core"),
    ("P221", "tddy-projects", "tddy-service"),
    ("P222", "tddy-rdp", "tddy-screenshare"),
    ("P223", "tddy-remote-git-repo", "tddy-service"),
    ("P224", "tddy-remote-shell", "tddy-credentials"),
    ("P225", "tddy-sandbox-darwin", "tddy-sandbox-runner"),
    ("P226", "tddy-sandbox-darwin", "tddy-service"),
    ("P227", "tddy-sandbox-qemu", "tddy-sandbox-runner"),
    ("P228", "tddy-sandbox-recipes", "tddy-core"),
    ("P229", "tddy-sandbox-runner", "tddy-agent-backend"),
    ("P230", "tddy-sandbox-runner", "tddy-core"),
    ("P231", "tddy-sandbox-runner", "tddy-discovery"),
    ("P232", "tddy-sandbox-runner", "tddy-service"),
    ("P233", "tddy-sandbox-runner", "tddy-tool-engine"),
    ("P234", "tddy-screen-sharing", "tddy-core"),
    ("P235", "tddy-screen-sharing", "tddy-credentials"),
    ("P236", "tddy-screen-sharing", "tddy-daemon-kernel"),
    ("P237", "tddy-screen-sharing", "tddy-host-service"),
    ("P238", "tddy-screen-sharing", "tddy-service"),
    ("P239", "tddy-screen-sharing", "tddy-ssh-key"),
    ("P240", "tddy-screenshare", "tddy-livekit"),
    ("P241", "tddy-screenshare", "tddy-service"),
    ("P242", "tddy-service", "tddy-core"),
    ("P243", "tddy-service", "tddy-tui"),
    ("P244", "tddy-session-actions", "tddy-changeset"),
    ("P245", "tddy-session-activity", "tddy-changeset"),
    ("P246", "tddy-session-activity", "tddy-coding-agent-specs"),
    ("P247", "tddy-session-activity", "tddy-core"),
    ("P248", "tddy-session-activity", "tddy-daemon-kernel"),
    ("P249", "tddy-session-activity", "tddy-daemon-sandbox"),
    ("P250", "tddy-session-activity", "tddy-discovery"),
    ("P251", "tddy-session-activity", "tddy-github"),
    ("P252", "tddy-session-activity", "tddy-projects"),
    ("P253", "tddy-session-activity", "tddy-service"),
    ("P254", "tddy-session-activity", "tddy-session-files"),
    ("P255", "tddy-session-activity", "tddy-tool-engine"),
    ("P256", "tddy-session-activity", "tddy-worktree-service"),
    ("P257", "tddy-session-agents", "tddy-agent-backend"),
    ("P258", "tddy-session-agents", "tddy-coding-agent-specs"),
    ("P259", "tddy-session-agents", "tddy-coding-subagent"),
    ("P260", "tddy-session-agents", "tddy-core"),
    ("P261", "tddy-session-agents", "tddy-daemon-kernel"),
    ("P262", "tddy-session-agents", "tddy-discovery"),
    ("P263", "tddy-session-agents", "tddy-github"),
    ("P264", "tddy-session-agents", "tddy-host-service"),
    ("P265", "tddy-session-agents", "tddy-model-registry"),
    ("P266", "tddy-session-agents", "tddy-projects"),
    ("P267", "tddy-session-agents", "tddy-service"),
    ("P268", "tddy-session-agents", "tddy-session-files"),
    ("P269", "tddy-session-agents", "tddy-session-sync"),
    ("P270", "tddy-session-agents", "tddy-subagent-worktree"),
    ("P271", "tddy-session-agents", "tddy-worktree-service"),
    ("P272", "tddy-session-files", "tddy-core"),
    ("P273", "tddy-session-files", "tddy-daemon-kernel"),
    ("P274", "tddy-session-files", "tddy-host-service"),
    ("P275", "tddy-session-files", "tddy-service"),
    ("P276", "tddy-session-files", "tddy-work-queue"),
    ("P277", "tddy-session-files", "tddy-workflow-recipes"),
    ("P278", "tddy-session-files", "tddy-worktree-service"),
    ("P279", "tddy-session-lifecycle", "tddy-accounts"),
    ("P280", "tddy-session-lifecycle", "tddy-agent-launch"),
    ("P281", "tddy-session-lifecycle", "tddy-automations"),
    ("P282", "tddy-session-lifecycle", "tddy-cli-sessions"),
    ("P283", "tddy-session-lifecycle", "tddy-coder"),
    ("P284", "tddy-session-lifecycle", "tddy-coding-agent-specs"),
    ("P285", "tddy-session-lifecycle", "tddy-coding-subagent"),
    ("P286", "tddy-session-lifecycle", "tddy-core"),
    ("P287", "tddy-session-lifecycle", "tddy-credentials"),
    ("P288", "tddy-session-lifecycle", "tddy-daemon-auth"),
    ("P289", "tddy-session-lifecycle", "tddy-daemon-kernel"),
    ("P290", "tddy-session-lifecycle", "tddy-daemon-sandbox"),
    ("P291", "tddy-session-lifecycle", "tddy-demo-vm-service"),
    ("P292", "tddy-session-lifecycle", "tddy-discovery"),
    ("P293", "tddy-session-lifecycle", "tddy-github"),
    ("P294", "tddy-session-lifecycle", "tddy-github-inbox"),
    ("P295", "tddy-session-lifecycle", "tddy-host-service"),
    ("P296", "tddy-session-lifecycle", "tddy-metrics-store"),
    ("P297", "tddy-session-lifecycle", "tddy-model-registry"),
    ("P298", "tddy-session-lifecycle", "tddy-projects"),
    ("P299", "tddy-session-lifecycle", "tddy-remote-shell"),
    ("P300", "tddy-session-lifecycle", "tddy-sandbox-runner"),
    ("P301", "tddy-session-lifecycle", "tddy-semantic-index"),
    ("P302", "tddy-session-lifecycle", "tddy-service"),
    ("P303", "tddy-session-lifecycle", "tddy-session-activity"),
    ("P304", "tddy-session-lifecycle", "tddy-session-agents"),
    ("P305", "tddy-session-lifecycle", "tddy-session-files"),
    ("P306", "tddy-session-lifecycle", "tddy-session-split"),
    ("P307", "tddy-session-lifecycle", "tddy-session-sync"),
    ("P308", "tddy-session-lifecycle", "tddy-spawn"),
    ("P309", "tddy-session-lifecycle", "tddy-ssh-key"),
    ("P310", "tddy-session-lifecycle", "tddy-subagent-worktree"),
    ("P311", "tddy-session-lifecycle", "tddy-supervisor"),
    ("P312", "tddy-session-lifecycle", "tddy-terminal-rpc"),
    ("P313", "tddy-session-lifecycle", "tddy-tool-engine"),
    ("P314", "tddy-session-lifecycle", "tddy-work-queue"),
    ("P315", "tddy-session-lifecycle", "tddy-workflow-recipes"),
    ("P316", "tddy-session-lifecycle", "tddy-worktree-service"),
    ("P317", "tddy-session-split", "tddy-cli-sessions"),
    ("P318", "tddy-session-split", "tddy-coding-agent-specs"),
    ("P319", "tddy-session-split", "tddy-core"),
    ("P320", "tddy-session-split", "tddy-daemon-auth"),
    ("P321", "tddy-session-split", "tddy-daemon-kernel"),
    ("P322", "tddy-session-split", "tddy-daemon-sandbox"),
    ("P323", "tddy-session-split", "tddy-discovery"),
    ("P324", "tddy-session-split", "tddy-git"),
    ("P325", "tddy-session-split", "tddy-github"),
    ("P326", "tddy-session-split", "tddy-host-service"),
    ("P327", "tddy-session-split", "tddy-projects"),
    ("P328", "tddy-session-split", "tddy-remote-shell"),
    ("P329", "tddy-session-split", "tddy-semantic-index"),
    ("P330", "tddy-session-split", "tddy-service"),
    ("P331", "tddy-session-split", "tddy-session-activity"),
    ("P332", "tddy-session-split", "tddy-session-agents"),
    ("P333", "tddy-session-split", "tddy-session-files"),
    ("P334", "tddy-session-split", "tddy-spawn"),
    ("P335", "tddy-session-split", "tddy-worktree-service"),
    ("P336", "tddy-session-sync", "tddy-service"),
    ("P337", "tddy-session-tool-client", "tddy-core"),
    ("P338", "tddy-session-tool-client", "tddy-github"),
    ("P339", "tddy-session-tool-client", "tddy-service"),
    ("P340", "tddy-session-worktree", "tddy-changeset"),
    ("P341", "tddy-session-worktree", "tddy-git"),
    ("P342", "tddy-spawn", "tddy-core"),
    ("P343", "tddy-spawn", "tddy-daemon-kernel"),
    ("P344", "tddy-spawn", "tddy-remote-shell"),
    ("P345", "tddy-spawn", "tddy-supervisor"),
    ("P346", "tddy-ssh-key", "tddy-core"),
    ("P347", "tddy-ssh-key", "tddy-remote-shell"),
    ("P348", "tddy-telegram", "tddy-core"),
    ("P349", "tddy-telegram", "tddy-daemon-kernel"),
    ("P350", "tddy-telegram", "tddy-github"),
    ("P351", "tddy-telegram", "tddy-service"),
    ("P352", "tddy-telegram-control", "tddy-coding-agent-specs"),
    ("P353", "tddy-telegram-control", "tddy-core"),
    ("P354", "tddy-telegram-control", "tddy-daemon-kernel"),
    ("P355", "tddy-telegram-control", "tddy-host-service"),
    ("P356", "tddy-telegram-control", "tddy-service"),
    ("P357", "tddy-telegram-control", "tddy-session-activity"),
    ("P358", "tddy-telegram-control", "tddy-session-lifecycle"),
    ("P359", "tddy-telegram-control", "tddy-spawn"),
    ("P360", "tddy-telegram-control", "tddy-telegram"),
    ("P361", "tddy-terminal-rpc", "tddy-daemon-kernel"),
    ("P362", "tddy-terminal-rpc", "tddy-service"),
    ("P363", "tddy-tool-engine", "tddy-automations"),
    ("P364", "tddy-tool-engine", "tddy-coding-agent-specs"),
    ("P365", "tddy-tool-engine", "tddy-core"),
    ("P366", "tddy-tool-engine", "tddy-daemon-kernel"),
    ("P367", "tddy-tool-engine", "tddy-discovery"),
    ("P368", "tddy-tool-engine", "tddy-remote-shell"),
    ("P369", "tddy-tool-engine", "tddy-service"),
    ("P370", "tddy-tool-engine", "tddy-worktree-service"),
    ("P371", "tddy-toolcall", "tddy-session-actions"),
    ("P372", "tddy-tools", "tddy-code-restructuring"),
    ("P373", "tddy-tools", "tddy-core"),
    ("P374", "tddy-tools", "tddy-discovery"),
    ("P375", "tddy-tools", "tddy-index-daemon"),
    ("P376", "tddy-tools", "tddy-lsp-executor"),
    ("P377", "tddy-tools", "tddy-sandbox-runner"),
    ("P378", "tddy-tools", "tddy-service"),
    ("P379", "tddy-tools", "tddy-session-activity"),
    ("P380", "tddy-tools", "tddy-session-tool-client"),
    ("P381", "tddy-tools", "tddy-ssh-key"),
    ("P382", "tddy-tools", "tddy-terminal-rpc"),
    ("P383", "tddy-tools", "tddy-tool-engine"),
    ("P384", "tddy-tools", "tddy-workflow-recipes"),
    ("P385", "tddy-tui", "tddy-core"),
    ("P386", "tddy-vm", "tddy-build"),
    ("P387", "tddy-vm", "tddy-build-qemu"),
    ("P388", "tddy-vm", "tddy-host-service"),
    ("P389", "tddy-vm", "tddy-service"),
    ("P390", "tddy-vnc", "tddy-screenshare"),
    ("P391", "tddy-work-queue", "tddy-core"),
    ("P392", "tddy-work-queue", "tddy-git"),
    ("P393", "tddy-work-queue", "tddy-github"),
    ("P394", "tddy-work-queue", "tddy-github-inbox"),
    ("P395", "tddy-work-queue", "tddy-service"),
    ("P396", "tddy-work-queue", "tddy-session-worktree"),
    ("P397", "tddy-workflow-engine", "tddy-agent-backend"),
    ("P398", "tddy-workflow-engine", "tddy-changeset"),
    ("P399", "tddy-workflow-engine", "tddy-toolcall"),
    ("P400", "tddy-workflow-recipes", "tddy-core"),
    ("P401", "tddy-workflow-recipes", "tddy-github"),
    ("P402", "tddy-worktree-service", "tddy-core"),
    ("P403", "tddy-worktree-service", "tddy-daemon-kernel"),
    ("P404", "tddy-worktree-service", "tddy-github"),
    ("P405", "tddy-worktree-service", "tddy-github-inbox"),
    ("P406", "tddy-worktree-service", "tddy-projects"),
    ("P407", "tddy-worktree-service", "tddy-remote-shell"),
    ("P408", "tddy-worktree-service", "tddy-service"),
    ("P409", "tddy-worktree-service", "tddy-ssh-key"),
    ("P410", "tddy-zed-extensions", "tddy-code-restructuring"),
    ("P411", "tddy-zed-extensions", "tddy-lsp"),
    ("P412", "tddy-actions", "tddy-fs"),
    ("P413", "tddy-actions", "tddy-task"),
    ("P414", "tddy-agent-backend", "tddy-fs"),
    ("P415", "tddy-agent-backend", "tddy-git-exec"),
    ("P416", "tddy-agent-backend", "tddy-session-store"),
    ("P417", "tddy-agent-launch", "tddy-actions"),
    ("P418", "tddy-agent-launch", "tddy-fs"),
    ("P419", "tddy-agent-launch", "tddy-git-exec"),
    ("P420", "tddy-agent-launch", "tddy-metrics"),
    ("P421", "tddy-agent-launch", "tddy-pty"),
    ("P422", "tddy-agent-launch", "tddy-sandbox"),
    ("P423", "tddy-agent-launch", "tddy-stdio"),
    ("P424", "tddy-agent-launch", "tddy-task"),
    ("P425", "tddy-agent-skills", "tddy-fs"),
    ("P426", "tddy-bsp", "tddy-actions"),
    ("P427", "tddy-bsp", "tddy-task"),
    ("P428", "tddy-build", "tddy-actions"),
    ("P429", "tddy-build", "tddy-fs"),
    ("P430", "tddy-build", "tddy-task"),
    ("P431", "tddy-changeset", "tddy-fs"),
    ("P432", "tddy-changeset", "tddy-session-store"),
    ("P433", "tddy-cli-sessions", "tddy-fs"),
    ("P434", "tddy-cli-sessions", "tddy-pty"),
    ("P435", "tddy-cli-sessions", "tddy-stdio"),
    ("P436", "tddy-cli-sessions", "tddy-task"),
    ("P437", "tddy-code-analysis", "tddy-fs"),
    ("P438", "tddy-code-restructuring", "tddy-fs"),
    ("P439", "tddy-code-restructuring", "tddy-git-exec"),
    ("P440", "tddy-code-restructuring", "tddy-task"),
    ("P441", "tddy-coder", "tddy-actions"),
    ("P442", "tddy-coder", "tddy-fs"),
    ("P443", "tddy-coder", "tddy-pty"),
    ("P444", "tddy-coder", "tddy-stdio"),
    ("P445", "tddy-coder", "tddy-task"),
    ("P446", "tddy-coding-agent-specs", "tddy-actions"),
    ("P447", "tddy-coding-agent-specs", "tddy-fs"),
    ("P448", "tddy-coding-subagent", "tddy-fs"),
    ("P449", "tddy-core", "tddy-session-store"),
    ("P450", "tddy-credential-sync", "tddy-fs"),
    ("P451", "tddy-credentials", "tddy-fs"),
    ("P452", "tddy-daemon-auth", "tddy-fs"),
    ("P453", "tddy-daemon-kernel", "tddy-fs"),
    ("P454", "tddy-daemon-kernel", "tddy-metrics"),
    ("P455", "tddy-daemon-kernel", "tddy-sandbox"),
    ("P456", "tddy-daemon-kernel", "tddy-stdio"),
    ("P457", "tddy-daemon-kernel", "tddy-task"),
    ("P458", "tddy-daemon-livekit", "tddy-fs"),
    ("P459", "tddy-daemon-livekit", "tddy-metrics"),
    ("P460", "tddy-daemon-rpc", "tddy-actions"),
    ("P461", "tddy-daemon-rpc", "tddy-fs"),
    ("P462", "tddy-daemon-rpc", "tddy-git-exec"),
    ("P463", "tddy-daemon-rpc", "tddy-task"),
    ("P464", "tddy-daemon-sandbox", "tddy-actions"),
    ("P465", "tddy-daemon-sandbox", "tddy-fs"),
    ("P466", "tddy-daemon-sandbox", "tddy-sandbox"),
    ("P467", "tddy-daemon-sandbox", "tddy-stdio"),
    ("P468", "tddy-daemon-sandbox", "tddy-task"),
    ("P469", "tddy-discovery", "tddy-fs"),
    ("P470", "tddy-git", "tddy-fs"),
    ("P471", "tddy-git", "tddy-git-exec"),
    ("P472", "tddy-github", "tddy-fs"),
    ("P473", "tddy-host-roster", "tddy-fs"),
    ("P474", "tddy-host-roster", "tddy-task"),
    ("P475", "tddy-host-service", "tddy-fs"),
    ("P476", "tddy-host-service", "tddy-task"),
    ("P477", "tddy-index-daemon", "tddy-fs"),
    ("P478", "tddy-index-daemon", "tddy-stdio"),
    ("P479", "tddy-index-daemon", "tddy-task"),
    ("P480", "tddy-livekit", "tddy-fs"),
    ("P481", "tddy-lsp", "tddy-fs"),
    ("P482", "tddy-lsp", "tddy-task"),
    ("P483", "tddy-lsp-executor", "tddy-fs"),
    ("P484", "tddy-lsp-executor", "tddy-task"),
    ("P485", "tddy-metrics-store", "tddy-fs"),
    ("P486", "tddy-metrics-store", "tddy-metrics"),
    ("P487", "tddy-model-registry", "tddy-fs"),
    ("P488", "tddy-model-registry", "tddy-task"),
    ("P489", "tddy-presenter", "tddy-fs"),
    ("P490", "tddy-presenter", "tddy-session-store"),
    ("P491", "tddy-projects", "tddy-fs"),
    ("P492", "tddy-projects", "tddy-git-exec"),
    ("P493", "tddy-pty", "tddy-task"),
    ("P494", "tddy-sandbox", "tddy-fs"),
    ("P495", "tddy-sandbox", "tddy-git-exec"),
    ("P496", "tddy-sandbox-cgroups", "tddy-fs"),
    ("P497", "tddy-sandbox-cgroups", "tddy-sandbox"),
    ("P498", "tddy-sandbox-darwin", "tddy-fs"),
    ("P499", "tddy-sandbox-darwin", "tddy-sandbox"),
    ("P500", "tddy-sandbox-qemu", "tddy-fs"),
    ("P501", "tddy-sandbox-qemu", "tddy-sandbox"),
    ("P502", "tddy-sandbox-recipes", "tddy-actions"),
    ("P503", "tddy-sandbox-recipes", "tddy-fs"),
    ("P504", "tddy-sandbox-recipes", "tddy-sandbox"),
    ("P505", "tddy-sandbox-runner", "tddy-fs"),
    ("P506", "tddy-sandbox-runner", "tddy-pty"),
    ("P507", "tddy-sandbox-runner", "tddy-sandbox"),
    ("P508", "tddy-sandbox-runner", "tddy-stdio"),
    ("P509", "tddy-sandbox-runner", "tddy-task"),
    ("P510", "tddy-semantic-index", "tddy-fs"),
    ("P511", "tddy-semantic-index", "tddy-task"),
    ("P512", "tddy-service", "tddy-fs"),
    ("P513", "tddy-session-actions", "tddy-fs"),
    ("P514", "tddy-session-actions", "tddy-session-store"),
    ("P515", "tddy-session-actions", "tddy-task"),
    ("P516", "tddy-session-activity", "tddy-fs"),
    ("P517", "tddy-session-activity", "tddy-git-exec"),
    ("P518", "tddy-session-agents", "tddy-fs"),
    ("P519", "tddy-session-agents", "tddy-git-exec"),
    ("P520", "tddy-session-catalog", "tddy-fs"),
    ("P521", "tddy-session-catalog", "tddy-session-store"),
    ("P522", "tddy-session-catalog", "tddy-task"),
    ("P523", "tddy-session-files", "tddy-fs"),
    ("P524", "tddy-session-files", "tddy-git-exec"),
    ("P525", "tddy-session-files", "tddy-sandbox"),
    ("P526", "tddy-session-lifecycle", "tddy-actions"),
    ("P527", "tddy-session-lifecycle", "tddy-fs"),
    ("P528", "tddy-session-lifecycle", "tddy-git-exec"),
    ("P529", "tddy-session-lifecycle", "tddy-metrics"),
    ("P530", "tddy-session-lifecycle", "tddy-sandbox"),
    ("P531", "tddy-session-lifecycle", "tddy-stdio"),
    ("P532", "tddy-session-lifecycle", "tddy-task"),
    ("P533", "tddy-session-split", "tddy-fs"),
    ("P534", "tddy-session-split", "tddy-git-exec"),
    ("P535", "tddy-session-split", "tddy-sandbox"),
    ("P536", "tddy-session-split", "tddy-task"),
    ("P537", "tddy-session-store", "tddy-actions"),
    ("P538", "tddy-session-store", "tddy-fs"),
    ("P539", "tddy-session-store", "tddy-task"),
    ("P540", "tddy-session-sync", "tddy-fs"),
    ("P541", "tddy-session-sync", "tddy-git-exec"),
    ("P542", "tddy-session-tool-client", "tddy-sandbox"),
    ("P543", "tddy-session-tool-client", "tddy-stdio"),
    ("P544", "tddy-session-worktree", "tddy-fs"),
    ("P545", "tddy-session-worktree", "tddy-git-exec"),
    ("P546", "tddy-session-worktree", "tddy-session-store"),
    ("P547", "tddy-spawn", "tddy-fs"),
    ("P548", "tddy-spawn", "tddy-git-exec"),
    ("P549", "tddy-spawn", "tddy-task"),
    ("P550", "tddy-subagent-worktree", "tddy-fs"),
    ("P551", "tddy-subagent-worktree", "tddy-git-exec"),
    ("P552", "tddy-supervisor", "tddy-fs"),
    ("P553", "tddy-supervisor", "tddy-stdio"),
    ("P554", "tddy-task", "tddy-fs"),
    ("P555", "tddy-telegram", "tddy-fs"),
    ("P556", "tddy-telegram-control", "tddy-fs"),
    ("P557", "tddy-terminal-rpc", "tddy-pty"),
    ("P558", "tddy-terminal-rpc", "tddy-task"),
    ("P559", "tddy-tool-engine", "tddy-fs"),
    ("P560", "tddy-tool-engine", "tddy-git-exec"),
    ("P561", "tddy-tool-engine", "tddy-task"),
    ("P562", "tddy-toolcall", "tddy-fs"),
    ("P563", "tddy-toolcall", "tddy-stdio"),
    ("P564", "tddy-tools", "tddy-fs"),
    ("P565", "tddy-tools", "tddy-sandbox"),
    ("P566", "tddy-tools", "tddy-stdio"),
    ("P567", "tddy-vm", "tddy-fs"),
    ("P568", "tddy-vm", "tddy-task"),
    ("P569", "tddy-work-queue", "tddy-fs"),
    ("P570", "tddy-work-queue", "tddy-git-exec"),
    ("P571", "tddy-workflow-engine", "tddy-fs"),
    ("P572", "tddy-workflow-engine", "tddy-session-store"),
    ("P573", "tddy-workflow-recipes", "tddy-fs"),
    ("P574", "tddy-workflow-recipes", "tddy-git-exec"),
    ("P575", "tddy-worktree-service", "tddy-fs"),
    ("P576", "tddy-worktree-service", "tddy-git-exec"),
    ("P577", "tddy-worktree-service", "tddy-task"),
    ("P578", "tddy-zed-extensions", "tddy-fs"),
    ("P579", "tddy-zed-extensions", "tddy-git-exec"),
    ("P580", "tddy-zed-extensions", "tddy-session-store"),
    ("P581", "tddy-agent-backend", "tddy-usage"),
    ("P582", "tddy-agent-launch", "tddy-process-capture"),
    ("P583", "tddy-agent-launch", "tddy-usage"),
    ("P584", "tddy-changeset", "tddy-graph"),
    ("P585", "tddy-coding-agent-specs", "tddy-usage"),
    ("P586", "tddy-coding-subagent", "tddy-usage"),
    ("P587", "tddy-core", "tddy-log"),
    ("P588", "tddy-graph", "tddy-fs"),
    ("P589", "tddy-log", "tddy-fs"),
    ("P590", "tddy-presenter", "tddy-log"),
    ("P591", "tddy-process-capture", "tddy-metrics"),
    ("P592", "tddy-session-activity", "tddy-usage"),
    ("P593", "tddy-session-agents", "tddy-usage"),
    ("P594", "tddy-session-lifecycle", "tddy-process-capture"),
    ("P595", "tddy-spawn", "tddy-usage"),
    ("P596", "tddy-usage", "tddy-fs"),
    ("P597", "tddy-workflow-engine", "tddy-graph"),
    ("T1", "tddy-agent-launch", "tddy-changeset"),
    ("T2", "tddy-coder", "tddy-changeset"),
    ("T3", "tddy-core", "tddy-session-catalog"),
    ("T4", "tddy-daemon-auth", "tddy-accounts"),
    ("T5", "tddy-daemon-auth", "tddy-daemon-livekit"),
    ("T6", "tddy-daemon-auth", "tddy-ssh-key"),
    ("T7", "tddy-daemon-livekit", "tddy-credentials"),
    ("T8", "tddy-daemon-rpc", "tddy-changeset"),
    ("T9", "tddy-daemon-rpc", "tddy-daemon-livekit"),
    ("T10", "tddy-daemon-rpc", "tddy-livekit"),
    ("T11", "tddy-daemon-rpc", "tddy-lsp"),
    ("T12", "tddy-daemon-rpc", "tddy-remote-shell"),
    ("T13", "tddy-daemon-rpc", "tddy-workflow-recipes"),
    ("T14", "tddy-daemon-sandbox", "tddy-coding-agent-specs"),
    ("T15", "tddy-daemon-sandbox", "tddy-session-tool-client"),
    ("T16", "tddy-github", "tddy-git"),
    ("T17", "tddy-github", "tddy-session-worktree"),
    ("T18", "tddy-host-service", "tddy-credentials"),
    ("T19", "tddy-livekit", "tddy-core"),
    ("T20", "tddy-livekit", "tddy-workflow-recipes"),
    ("T21", "tddy-lsp-executor", "tddy-code-restructuring"),
    ("T22", "tddy-model-registry", "tddy-session-lifecycle"),
    ("T23", "tddy-sandbox-darwin", "tddy-sandbox-recipes"),
    ("T24", "tddy-sandbox-darwin", "tddy-session-tool-client"),
    ("T25", "tddy-screen-sharing", "tddy-credential-sync"),
    ("T26", "tddy-screen-sharing", "tddy-livekit"),
    ("T27", "tddy-service", "tddy-terminal-rpc"),
    ("T28", "tddy-service", "tddy-workflow-recipes"),
    ("T29", "tddy-session-files", "tddy-livekit"),
    ("T30", "tddy-session-lifecycle", "tddy-changeset"),
    ("T31", "tddy-session-lifecycle", "tddy-daemon-livekit"),
    ("T32", "tddy-session-lifecycle", "tddy-host-roster"),
    ("T33", "tddy-session-lifecycle", "tddy-livekit"),
    ("T34", "tddy-session-lifecycle", "tddy-sandbox-cgroups"),
    ("T35", "tddy-session-lifecycle", "tddy-session-tool-client"),
    ("T36", "tddy-session-worktree", "tddy-remote-shell"),
    ("T37", "tddy-spawn", "tddy-coder"),
    ("T38", "tddy-spawn", "tddy-discovery"),
    ("T39", "tddy-supervisor", "tddy-coding-agent-specs"),
    ("T40", "tddy-telegram-control", "tddy-agent-launch"),
    ("T41", "tddy-telegram-control", "tddy-github"),
    ("T42", "tddy-telegram-control", "tddy-projects"),
    ("T43", "tddy-tool-engine", "tddy-changeset"),
    ("T44", "tddy-tool-engine", "tddy-session-lifecycle"),
    ("T45", "tddy-tool-engine", "tddy-work-queue"),
    ("T46", "tddy-tools", "tddy-changeset"),
    ("T47", "tddy-tools", "tddy-coding-agent-specs"),
    ("T48", "tddy-tools", "tddy-github"),
    ("T49", "tddy-work-queue", "tddy-changeset"),
    ("T50", "tddy-workflow-recipes", "tddy-changeset"),
    ("T51", "tddy-workflow-recipes", "tddy-work-queue"),
    ("T52", "tddy-worktree-service", "tddy-daemon-auth"),
    ("T53", "tddy-worktree-service", "tddy-daemon-livekit"),
    ("T54", "tddy-worktree-service", "tddy-livekit"),
    ("T55", "tddy-worktree-service", "tddy-session-lifecycle"),
    ("T56", "tddy-agent-backend", "tddy-sandbox"),
    ("T57", "tddy-bsp", "tddy-fs"),
    ("T58", "tddy-coding-subagent", "tddy-actions"),
    ("T59", "tddy-core", "tddy-actions"),
    ("T60", "tddy-core", "tddy-fs"),
    ("T61", "tddy-core", "tddy-task"),
    ("T62", "tddy-daemon-rpc", "tddy-sandbox"),
    ("T63", "tddy-daemon-sandbox", "tddy-git-exec"),
    ("T64", "tddy-presenter", "tddy-git-exec"),
    ("T65", "tddy-screen-sharing", "tddy-fs"),
    ("T66", "tddy-telegram-control", "tddy-actions"),
    ("T67", "tddy-terminal-rpc", "tddy-fs"),
    ("T68", "tddy-tui", "tddy-fs"),
    ("T69", "tddy-workflow-recipes", "tddy-stdio"),
    ("T70", "tddy-zed-extensions", "tddy-task"),
    ("T71", "tddy-daemon-rpc", "tddy-process-capture"),
    ("T72", "tddy-presenter", "tddy-graph"),
    ("T73", "tddy-session-lifecycle", "tddy-usage"),
    ("T74", "tddy-usage", "tddy-coding-agent-specs"),
}


def read(name, default=None):
    """A file the Bazel test names in its environment, or the one beside this file."""
    path = os.environ.get(name) or default
    if not path:
        raise AssertionError(f"{name} is not set: run `bazel test //tools/flat-dependencies:guard_test`")
    return Path(path).read_text(encoding="utf-8")


class Repository(unittest.TestCase):
    def test_the_packages_follow_the_flat_dependency_policy(self):
        crates, found = guard.edges(read("RULES").splitlines())
        self.assertIn("tddy-fs", crates, "the query found no packages")

        problems = guard.problems(
            crates,
            found,
            guard.classes(json.loads(read("CLASSES", HERE / "crates.json"))),
            guard.allowlist(json.loads(read("ALLOWLIST", HERE / "allowlist.json"))),
            MAY_STAY,
            guard.members(read("CARGO_TOML", HERE.parent.parent / "Cargo.toml")),
        )

        if problems:
            self.fail("\n\n" + "\n\n".join(f"* {problem}" for problem in problems))

    def test_every_workspace_crate_has_one_class(self):
        rows = guard.classes(json.loads(read("CLASSES", HERE / "crates.json")))
        packages = [package for package, _ in rows]

        self.assertEqual(sorted(packages), sorted(guard.members(read("CARGO_TOML", HERE.parent.parent / "Cargo.toml"))))
        self.assertEqual([row for row in rows if row[1] is None], [], "a class that the guard does not know")

    def test_the_allowlist_and_its_lock_say_the_same(self):
        rows = guard.allowlist(json.loads(read("ALLOWLIST", HERE / "allowlist.json")))

        self.assertEqual({(row.row, *row.edge) for row in rows}, MAY_STAY)


def rule(name, kind, *inputs, testonly=False):
    attributes = [{"name": "testonly", "booleanValue": True}] if testonly else []
    return json.dumps(
        {"type": "RULE", "rule": {"name": name, "ruleClass": kind, "ruleInput": list(inputs), "attribute": attributes}}
    )


class Reading(unittest.TestCase):
    def test_an_edge_goes_from_a_target_to_a_target_of_another_package(self):
        crates, edges = guard.edges(
            [
                rule("//packages/tddy-a:tddy-a", "rust_library", "//packages/tddy-a:src/lib.rs", "//packages/tddy-b:tddy-b", "@crates//:serde"),
                rule("//packages/tddy-a:test-a", "rust_test", "//packages/tddy-a:tddy-a", "//packages/tddy-b:tddy-b"),
                rule("//packages/tddy-a:fakes", "rust_library", "//packages/tddy-c:tddy-c", testonly=True),
                rule("//packages/tddy-a:other_name", "alias", "//packages/tddy-d:tddy-d"),
            ]
        )
        self.assertEqual(crates, {"tddy-a"})
        self.assertEqual(
            edges,
            {
                ("//packages/tddy-a:tddy-a", "//packages/tddy-b:tddy-b"): PRODUCTION,
                ("//packages/tddy-a:test-a", "//packages/tddy-b:tddy-b"): TEST_ONLY,
                ("//packages/tddy-a:fakes", "//packages/tddy-c:tddy-c"): TEST_ONLY,
                ("//packages/tddy-a:other_name", "//packages/tddy-d:tddy-d"): PRODUCTION,
            },
        )

    def test_a_target_named_api_stands_apart_from_the_rest_of_its_crate(self):
        self.assertEqual(guard.node_of("//packages/tddy-a/api:api"), "tddy-a:api")
        self.assertEqual(guard.node_of("//packages/tddy-a/api:api-cargo-files"), "tddy-a")
        self.assertEqual(guard.node_of("//packages/tddy-a:tddy-a"), "tddy-a")
        self.assertEqual(guard.node_of("//packages/tddy-a:src/api.rs"), "tddy-a")
        self.assertEqual(guard.node_of("//packages/tddy-a/part/api:api"), "tddy-a/part:api")
        self.assertEqual(guard.node_of("//packages/tddy-a/part:part"), "tddy-a/part")
        self.assertEqual(guard.node_of("//packages/tddy-desktop/src-tauri:tddy-desktop"), "tddy-desktop/src-tauri")
        self.assertIsNone(guard.node_of("//tools/flat-dependencies:guard_test"))

    def test_the_api_subpackage_belongs_to_its_crate_and_a_part_is_a_package_of_its_own(self):
        packages, edges = guard.edges(
            [
                rule("//packages/tddy-a/api:api", "rust_library", "//packages/tddy-a/api:mod.rs"),
                rule("//packages/tddy-a:tddy-a", "rust_library", "//packages/tddy-a/api:api", "//packages/tddy-a/part:part"),
                rule("//packages/tddy-a/part:part", "rust_library", "//packages/tddy-a/part:src/lib.rs"),
            ]
        )
        self.assertEqual(packages, {"tddy-a", "tddy-a/part"})
        self.assertEqual(
            edges,
            {
                ("//packages/tddy-a:tddy-a", "//packages/tddy-a/api:api"): PRODUCTION,
                ("//packages/tddy-a:tddy-a", "//packages/tddy-a/part:part"): PRODUCTION,
            },
        )

    def test_inside_a_package_only_the_edges_between_libraries_and_with_its_api_are_read(self):
        a, api, other, name = "//packages/tddy-a:tddy-a", "//packages/tddy-a/api:api", "//packages/tddy-a:other", "//packages/tddy-a:name"
        _, edges = guard.edges(
            [
                rule(api, "rust_library", "//packages/tddy-a/api:mod.rs", "//packages/tddy-a:texts"),
                rule(a, "rust_library", api, other, name, "//packages/tddy-a:src/lib.rs", "//packages/tddy-a:tddy-a-build-script"),
                rule(other, "rust_library", "//packages/tddy-a:src/other.rs"),
                rule(name, "alias", other),
                rule("//packages/tddy-a:texts", "filegroup", "//packages/tddy-a:README.md"),
                rule("//packages/tddy-a:tddy-a-build-script", "cargo_build_script", "//packages/tddy-a:build.rs"),
                rule("//packages/tddy-a:bin-a", "rust_binary", a),
                rule("//packages/tddy-a:fakes", "rust_library", a, testonly=True),
                rule("//packages/tddy-a:test-a", "rust_test", a, api),
            ]
        )
        self.assertEqual(
            edges,
            {
                (a, api): PRODUCTION,
                (a, other): PRODUCTION,
                (a, name): PRODUCTION,
                ("//packages/tddy-a:test-a", api): TEST_ONLY,
            },
        )

    def test_a_dependency_of_crates_is_test_only_when_nothing_but_tests_have_it(self):
        library, test, b, c = "//packages/tddy-a:tddy-a", "//packages/tddy-a:test-a", "//packages/tddy-b:tddy-b", "//packages/tddy-c:tddy-c"
        self.assertEqual(
            guard.by_crate({(library, b): PRODUCTION, (test, b): TEST_ONLY, (test, c): TEST_ONLY}),
            {
                ("tddy-a", "tddy-b"): (PRODUCTION, [(library, b), (test, b)]),
                ("tddy-a", "tddy-c"): (TEST_ONLY, [(test, c)]),
            },
        )

    def test_what_the_tests_of_a_dependency_have_is_not_reached(self):
        a, b, b_test, c = "//packages/tddy-a:tddy-a", "//packages/tddy-b:tddy-b", "//packages/tddy-b:test-b", "//packages/tddy-c:tddy-c"
        d = "//packages/tddy-d:tddy-d"
        found = {(a, b): PRODUCTION, (b, c): PRODUCTION, (b_test, d): TEST_ONLY}

        self.assertEqual(guard.reached_from("tddy-a", found), {"tddy-b", "tddy-c"})

    def test_the_tables_are_read(self):
        config = {
            "crates": {
                "tddy-a": {"path": "packages/tddy-a", "class": "deep_module", "note": ""},
                "tddy-b": {"path": "packages/tddy-b", "class": "contract", "note": ""},
                "tddy-c": {"path": "packages/tddy-c", "class": "something", "note": ""},
                "tddy-a-interface": {"path": "packages/tddy-a-interface", "class": "interface", "note": ""},
                "tddy-a-memory": {"path": "packages/tddy-a-memory", "class": "library_for_tests", "note": ""},
                "tddy-a-whole": {"path": "packages/tddy-a/whole", "class": "wiring", "note": ""},
                "tddy-a-whole-flows": {"path": "packages/tddy-a/whole/flows", "class": "wiring_tests_only", "note": ""},
                "tddy-desktop": {"path": "packages/tddy-desktop/src-tauri", "class": "wiring", "note": ""},
            }
        }
        self.assertEqual(
            guard.classes(config),
            [
                ("tddy-a", DEEP),
                ("tddy-b", LEAF),
                ("tddy-c", None),
                ("tddy-a-interface", INTERFACE),
                ("tddy-a-memory", FOR_TESTS),
                ("tddy-a/whole", WIRING),
                ("tddy-a/whole/flows", WIRING),
                ("tddy-desktop/src-tauri", WIRING),
            ],
        )
        rows = {"rows": [{"row": "P1", "from": "tddy-a", "to": "tddy-b"}, {"row": "T7", "from": "tddy-c", "to": "tddy-b", "waits_for": "#12"}]}
        self.assertEqual(
            guard.allowlist(rows),
            [Allowed("P1", PRODUCTION, ("tddy-a", "tddy-b")), Allowed("T7", TEST_ONLY, ("tddy-c", "tddy-b"), "#12")],
        )
        cargo = '[workspace]\nresolver = "2"\nmembers = [\n    "packages/tddy-a",\n    # a comment\n    "packages/tddy-desktop/src-tauri",\n]\n'
        self.assertEqual(guard.members(cargo), {"tddy-a", "tddy-desktop/src-tauri"})


def edge(crate, other, kind=PRODUCTION):
    """The edge from the library of a crate, or from its test, to the library of another crate."""
    source = crate if kind == PRODUCTION else "test-a"
    return {(f"//packages/{crate}:{source}", f"//packages/{other}:{other}"): kind}


def to(target, other, kind=PRODUCTION):
    """The edge from one target to another."""
    return {(target, other): kind}


class Rule(unittest.TestCase):
    """tddy-lib is a library, tddy-one and tddy-two are deep modules with an interface crate, tddy-top a wiring node."""

    CLASSES = {
        "tddy-lib": LEAF,
        "tddy-one": DEEP,
        "tddy-one-interface": INTERFACE,
        "tddy-two": DEEP,
        "tddy-two-interface": INTERFACE,
        "tddy-top": WIRING,
    }
    WITH_MEMORY = [*CLASSES.items(), ("tddy-memory", FOR_TESTS)]

    def assert_problems(self, edges, *expected, allowed=(), may_stay=None, classes=None, cargo_members=frozenset()):
        locked = {(row.row, *row.edge) for row in allowed} if may_stay is None else may_stay
        rows = list(self.CLASSES.items()) if classes is None else classes
        crates = {*self.CLASSES, "tddy-memory"} if classes is self.WITH_MEMORY else set(self.CLASSES)
        crates |= {crate for crate, _ in rows if "/" in crate}
        found = guard.problems(crates, edges, rows, list(allowed), locked, cargo_members)
        self.assertEqual(len(found), len(expected), found)
        for text, part in zip(found, expected):
            self.assertIn(part, text)

    def test_what_the_rule_permits_is_no_problem(self):
        self.assert_problems(
            edge("tddy-one", "tddy-lib") | edge("tddy-top", "tddy-one") | edge("tddy-top", "tddy-lib", TEST_ONLY)
        )

    def test_a_deep_module_may_use_the_interface_of_another_and_its_own(self):
        self.assert_problems(
            edge("tddy-one", "tddy-two-interface")
            | edge("tddy-one", "tddy-two-interface", TEST_ONLY)
            | edge("tddy-two", "tddy-two-interface")
            | edge("tddy-top", "tddy-two-interface")
        )

    def test_an_interface_may_use_libraries_and_other_interfaces(self):
        self.assert_problems(
            edge("tddy-one-interface", "tddy-lib") | edge("tddy-one-interface", "tddy-two-interface", TEST_ONLY)
        )

    def test_an_interface_on_an_implementation_is_a_problem_its_own_too_and_no_row_helps(self):
        row = Allowed("P1", PRODUCTION, ("tddy-one-interface", "tddy-two"))
        self.assert_problems(
            edge("tddy-one-interface", "tddy-two") | edge("tddy-two-interface", "tddy-two", TEST_ONLY),
            "tddy-one-interface (interface) depends on tddy-two (deep module). An interface depends on",
            "tddy-two-interface (interface) depends on tddy-two (deep module), in its tests only.",
            "P1 of the allowlist",
            allowed=[row],
        )

    def test_an_interface_on_a_wiring_node_is_a_problem(self):
        self.assert_problems(edge("tddy-one-interface", "tddy-top"), "Only a wiring node may depend on a wiring node")

    def test_a_library_on_an_interface_is_a_problem(self):
        self.assert_problems(
            edge("tddy-lib", "tddy-one-interface"), "tddy-lib (library or contract) depends on tddy-one-interface (interface)"
        )

    def test_an_implementation_may_use_the_api_target_of_another_and_its_own(self):
        self.assert_problems(
            to("//packages/tddy-one:tddy-one", "//packages/tddy-two/api:api")
            | to("//packages/tddy-one:tddy-one", "//packages/tddy-one/api:api")
            | to("//packages/tddy-one:test-a", "//packages/tddy-two/api:api", TEST_ONLY)
            | to("//packages/tddy-one/api:api", "//packages/tddy-two/api:api")
            | to("//packages/tddy-one/api:api", "//packages/tddy-two-interface:tddy-two-interface")
            | to("//packages/tddy-one/api:api", "//packages/tddy-lib:tddy-lib")
            | to("//packages/tddy-one:tddy-one", "//packages/tddy-top/api:api")
        )

    def test_an_api_target_on_an_implementation_is_a_problem_its_own_too(self):
        self.assert_problems(
            to("//packages/tddy-one/api:api", "//packages/tddy-one:tddy-one")
            | to("//packages/tddy-one/api:api", "//packages/tddy-two:tddy-two"),
            "tddy-one:api (interface) depends on tddy-one (deep module). An interface depends on",
            "tddy-one:api (interface) depends on tddy-two (deep module). An interface depends on",
        )

    def test_a_library_on_an_api_target_is_a_problem(self):
        self.assert_problems(
            to("//packages/tddy-lib:tddy-lib", "//packages/tddy-one/api:api"), "tddy-lib (library or contract) depends on"
        )

    def test_two_implementations_in_one_package_are_a_problem_too(self):
        self.assert_problems(
            to("//packages/tddy-one:tddy-one", "//packages/tddy-one:other")
            | to("//packages/tddy-lib:tddy-lib", "//packages/tddy-lib:other")
            | to("//packages/tddy-top:tddy-top", "//packages/tddy-top:other"),
            "//packages/tddy-one:tddy-one -> //packages/tddy-one:other",
        )

    def test_a_program_in_a_deep_module_is_judged_as_its_package(self):
        self.assert_problems(
            to("//packages/tddy-one:bin-one", "//packages/tddy-two:tddy-two"),
            "tddy-one (deep module) depends on tddy-two (deep module)",
        )

    def test_the_parts_of_a_crate_follow_the_same_rule(self):
        parts = [*self.CLASSES.items(), ("tddy-top/one", DEEP), ("tddy-top/two", DEEP)]
        one, two = "//packages/tddy-top/one:one", "//packages/tddy-top/two:two"
        self.assert_problems(to("//packages/tddy-top:tddy-top", one) | to(one, "//packages/tddy-top/two/api:api"), classes=parts)
        self.assert_problems(
            to(one, two) | to(one, "//packages/tddy-top:tddy-top"),
            "tddy-top/one (deep module) depends on tddy-top/two (deep module)",
            "tddy-top/one (deep module) depends on tddy-top (wiring node)",
            classes=parts,
        )

    def test_a_whole_part_joins_a_crate_and_its_parts(self):
        parts = [*self.CLASSES.items(), ("tddy-one/sessions", DEEP), ("tddy-one/whole", WIRING), ("tddy-one/whole/flows", WIRING)]
        whole, flows = "//packages/tddy-one/whole:whole", "//packages/tddy-one/whole/flows:test-flows"
        self.assert_problems(
            to("//packages/tddy-one:tddy-one", "//packages/tddy-one/sessions/api:api")
            | to(whole, "//packages/tddy-one:tddy-one")
            | to(whole, "//packages/tddy-one/sessions:sessions")
            | to(flows, whole, TEST_ONLY)
            | to(flows, "//packages/tddy-two:tddy-two", TEST_ONLY),
            classes=parts,
        )

    def test_a_wiring_level_test_of_a_deep_module_is_a_problem(self):
        parts = [*self.CLASSES.items(), ("tddy-one/whole/flows", WIRING)]
        self.assert_problems(
            to("//packages/tddy-one:test-a", "//packages/tddy-one/whole/flows:flows", TEST_ONLY),
            "tddy-one (deep module) depends on tddy-one/whole/flows (wiring node), in its tests only.",
            classes=parts,
        )

    def test_a_package_that_the_query_does_not_read_is_a_problem(self):
        self.assert_problems(
            to("//packages/tddy-top:tddy-top", "//packages/tddy-top/new:new"), "Add packages/tddy-top/new to FLAT_DEPENDENCY_PACKAGES"
        )

    def test_an_alias_named_api_hides_no_implementation(self):
        api, two = "//packages/tddy-two/api:api", "//packages/tddy-two:tddy-two"
        _, found = guard.edges([rule(api, "alias", two), rule(two, "rust_library")])
        self.assert_problems(found, "tddy-two:api (interface) depends on tddy-two (deep module)")

    def test_an_alias_hides_no_implementation(self):
        def alias(target, actual, user="//packages/tddy-one:tddy-one"):
            lines = [rule(target, "alias", actual), rule(user, "rust_library", target)]
            return guard.edges(lines)[1]

        two = "//packages/tddy-two:tddy-two"
        # In the interface, in the module itself, in a library, in a wiring node, and outside packages/.
        self.assert_problems(alias("//packages/tddy-two-interface:tddy-two-interface", two), "tddy-two-interface (interface) depends")
        self.assert_problems(alias("//packages/tddy-two:interface", two), "//packages/tddy-one:tddy-one -> //packages/tddy-two:interface")
        self.assert_problems(alias("//packages/tddy-lib:two", two), "tddy-lib (library or contract) depends on tddy-two")
        self.assert_problems(alias("//packages/tddy-top:two", two), "tddy-one (deep module) depends on tddy-top (wiring node)")
        self.assert_problems({("//packages/tddy-one:tddy-one", "//tools:two"): PRODUCTION}, "cannot see what is behind it")

    def test_a_target_outside_packages_is_a_problem_only_where_the_rule_binds(self):
        self.assert_problems(
            {
                ("//packages/tddy-top:tddy-top", "//tools:two"): PRODUCTION,
                ("//packages/tddy-lib:test-a", "//docs/some:table.csv"): TEST_ONLY,
                ("//packages/tddy-one:test-a", "//:workspace-cargo-files"): TEST_ONLY,
                ("//packages/tddy-one:test-a", "//:dev.daemon.yaml"): TEST_ONLY,
                ("//packages/tddy-one:tddy-one-build-script", "//bazel:protoc"): PRODUCTION,
            }
        )

    def test_the_tests_of_any_crate_may_use_a_library_for_tests(self):
        self.assert_problems(
            edge("tddy-lib", "tddy-memory", TEST_ONLY)
            | edge("tddy-one-interface", "tddy-memory", TEST_ONLY)
            | edge("tddy-one", "tddy-memory", TEST_ONLY)
            | edge("tddy-memory", "tddy-lib", TEST_ONLY),
            classes=self.WITH_MEMORY,
        )

    def test_a_program_on_a_library_for_tests_is_a_problem(self):
        self.assert_problems(
            edge("tddy-top", "tddy-memory"), "tddy-top -> tddy-memory is an edge of a program", classes=self.WITH_MEMORY
        )

    def test_a_library_for_tests_that_is_not_testonly_is_a_problem(self):
        self.assert_problems(edge("tddy-memory", "tddy-lib"), "Set `testonly = True`", classes=self.WITH_MEMORY)

    def test_a_library_for_tests_on_an_implementation_is_a_problem(self):
        self.assert_problems(
            edge("tddy-memory", "tddy-one", TEST_ONLY),
            "tddy-memory (library for tests) depends on tddy-one (deep module), in its tests only.",
            classes=self.WITH_MEMORY,
        )

    def test_the_text_names_every_target(self):
        self.assert_problems(
            edge("tddy-one", "tddy-two") | edge("tddy-one", "tddy-two", TEST_ONLY),
            "\n    //packages/tddy-one:tddy-one -> //packages/tddy-two:tddy-two"
            "\n    //packages/tddy-one:test-a -> //packages/tddy-two:tddy-two",
        )

    def test_a_deep_module_on_another_is_a_problem_in_tests_too(self):
        self.assert_problems(
            edge("tddy-one", "tddy-two") | edge("tddy-two", "tddy-one", TEST_ONLY),
            "tddy-one (deep module) depends on tddy-two (deep module). A deep module",
            "tddy-two (deep module) depends on tddy-one (deep module), in its tests only.",
        )

    def test_a_row_permits_its_edge_and_only_in_its_kind(self):
        row = Allowed("T1", TEST_ONLY, ("tddy-one", "tddy-two"))
        self.assert_problems(edge("tddy-one", "tddy-two", TEST_ONLY), allowed=[row])
        self.assert_problems(edge("tddy-one", "tddy-two"), "Do not add the edge", "T1 of the allowlist", allowed=[row])

    def test_a_library_reaches_up_to_nothing_and_no_row_helps(self):
        row = Allowed("P1", PRODUCTION, ("tddy-lib", "tddy-one"))
        self.assert_problems(edge("tddy-lib", "tddy-one"), "the allowlist cannot permit it", "P1 of the allowlist", allowed=[row])

    def test_a_deep_module_on_a_wiring_node_is_a_problem(self):
        self.assert_problems(edge("tddy-one", "tddy-top"), "Only a wiring node may depend on a wiring node")

    def test_a_row_whose_edge_is_gone_has_to_go(self):
        self.assert_problems({}, "Delete the row", allowed=[Allowed("P1", PRODUCTION, ("tddy-one", "tddy-two"))])

    def test_a_row_may_wait_for_a_pull_request_that_brings_the_crate_onto_bazel(self):
        self.assert_problems({}, allowed=[Allowed("T1", TEST_ONLY, ("tddy-off", "tddy-two"), "#1343")])
        self.assert_problems({}, "Delete the row", allowed=[Allowed("T1", TEST_ONLY, ("tddy-off", "tddy-two"))])
        self.assert_problems({}, "Delete the row", allowed=[Allowed("T1", TEST_ONLY, ("tddy-one", "tddy-two"), "#1343")])

    def test_the_allowlist_and_its_lock_say_the_same(self):
        row = Allowed("P1", PRODUCTION, ("tddy-one", "tddy-two"))
        self.assert_problems(edge("tddy-one", "tddy-two"), "The list may only shrink", allowed=[row], may_stay=set())
        self.assert_problems({}, "is no longer on the allowlist", allowed=[], may_stay={("P1", "tddy-one", "tddy-two")})

    def test_the_number_of_a_deleted_row_is_never_used_again(self):
        again = Allowed("P1", PRODUCTION, ("tddy-two", "tddy-one"))
        self.assert_problems(
            edge("tddy-two", "tddy-one"),
            "The list may only shrink",
            "is no longer on the allowlist",
            allowed=[again],
            may_stay={("P1", "tddy-one", "tddy-two")},
        )

    def test_every_crate_has_one_class_and_every_class_a_crate(self):
        rows = [
            ("tddy-lib", LEAF),
            ("tddy-one", None),
            ("tddy-two", DEEP),
            ("tddy-two", LEAF),
            ("tddy-gone", LEAF),
            ("tddy-one-interface", LEAF),
            ("tddy-two-interface", INTERFACE),
        ]
        self.assert_problems(
            {},
            "tddy-top has no class",
            "there is no such crate",
            "none that the guard knows",
            "no others. Correct the name or the class",
            "more than one row",
            "tddy-two, which is no deep module",
            classes=rows,
        )
        self.assert_problems({}, "no others. Correct the name", classes=list((self.CLASSES | {"tddy-lib": INTERFACE}).items()))

    def test_a_crate_not_on_bazel_yet_has_a_class_and_a_crate_without_one_is_named(self):
        self.assert_problems({}, classes=[*self.CLASSES.items(), ("tddy-off", DEEP)], cargo_members={"tddy-off"})
        self.assert_problems({}, "tddy-new has no class", cargo_members={"tddy-new"})


if __name__ == "__main__":
    unittest.main()
