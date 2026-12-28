#!/usr/bin/env bash
# Run the recommended Ghostty-web demo server.
# Usage: ./serve_term.sh
# Serves at http://localhost:8080
exec bun x @ghostty-web/demo@next
