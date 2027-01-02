# 2027-01-02 — The account accesses name their `gh`

**Type:** Refactor (#1720, `#flat-t4` 24c)

- The work-item, work-queue and schedule-watch account accesses are given the `gh` this daemon forks
  (`forked_gh`), which `SessionAccountAccess` used to build for itself.
