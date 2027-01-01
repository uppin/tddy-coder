# 2027-01-01 — `restructure` re-points callers that import a moved module's items in a group

A cross-crate move re-points `use tddy_x::module::{a, b};` and gives the caller's crate the dependency it
needs. Such callers kept the old path, and `check --deep` did not say so.
