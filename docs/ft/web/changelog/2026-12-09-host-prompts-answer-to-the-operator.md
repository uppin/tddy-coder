# 2026-12-09 — The hosts screen's add-key flow answers to the operator alone

The passphrase dialog's three daemon RPCs — the add that raises the question, the feed that
shows it, the answer that spends it — accepted any valid session token, and a session's agent
holds one minted under its operator's login. An agent could read its operator's pending
questions, including the private-key paths they name, spend a question's one answer with a
passphrase of its own choosing, and raise an add-key prompt in the operator's name.

Each of the three now reads the token's signed principal as well as its login: an agent's token
and a daemon relay's are refused before any question is raised or streamed, and an agent's
answer is refused exactly as an answer to a question that never existed, leaving the question
unspent for the operator it belongs to. The rule holds on whichever host serves the call,
including a peer reached through forwarding.

The operator's own browser flow is unchanged: same dialog, same encryption, same expiry.
