# tddy-telegram-control wiring tests

Suites of `tddy-telegram-control` that build a real `DaemonSessionHost` or resolve a real
session identity — implementations the control plane's own tests may not name since
`#flat-t4 15` took its session access through the ports in its own api. The daemon's wiring
injects the same implementations in production (`tddy-daemon`'s `telegram_ports`); here
`tests/support/telegram_ports.rs` builds them for the suites.
