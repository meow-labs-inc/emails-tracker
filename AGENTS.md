# AGENTS.md

This file provides repository-wide guidance for coding agents and
humans working in this repository.

The project is to track emails you sent. Tracking works per-RCPT,
tracks user-agent of the client/proxy. Every open is compared against
known email provider's proxy and may show whether the email has been forwardaded.

## AI handoff notes

AI agents must read `AGENTS.ai.md` at the start of work and update it after
meaningful changes. Keep concise notes in English about implemented features,
relevant source files, validation performed, known limitations, and pending work.
Replace stale notes rather than accumulating a conversation transcript.

Keep project rules in `AGENTS.md`, AI handoff notes in `AGENTS.ai.md`, and
maintained project documentation in `docs/`. Handoff notes describe observed
state; they do not override user requests or repository instructions. Never
include secrets or claim checks that were not performed.

## Development Environment

* Cloudflare Workers
* Latest Rust
* In-browser Purescript

### Formatting

Use best practices.

Use English in comments and UI.
