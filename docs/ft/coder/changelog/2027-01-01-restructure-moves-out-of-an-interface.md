# 2027-01-01 — A restructuring moves modules out of a crate's interface

- A plan line can take a module, or a set of them, out of a crate's `api/` directory and into another crate,
  a crate it creates, or another interface.
- The dependencies the modules need go with them, and the interface can go on offering the same names.
