# tddy-projects-contract

A project row (`ProjectData` and the values it holds, with the pure `refuse_if_deleted` check) and `ProjectStore`, the
port callers reach the registry through. It has no storage: `tddy-projects` implements the port over `projects.yaml`, and
`tddy-projects/api` offers the same names to deep modules.
