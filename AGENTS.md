---
created_on: 2026-10-14 17:18
last_modified: 2026-11-30 17:00
status: current
---

# Firecrawl CLI

`firecrawl` scrapes pages, maps websites, searches the web, and manages autonomous Firecrawl tasks.

## Commands

- Prepare dependencies: `just setup`.
- Format: `just fmt`.
- Run: `just run scrape https://example.com`.
- Agent mode: `just run-ai scrape https://example.com`.
- Test: `just test`.
- Format and lint: `just lint`.
- Full gates: `just check`.
- Release build: `just build`, producing `bin/firecrawl`.

## Contracts

- Never send an option the user left unset, or document a client default for a value the server decides.
- Keep `firecrawl <URL>`, `scrape`, `map`, `search`, and `agent <PROMPT|JOB_ID>` with the flags, output text, and JSON shapes in `tests/parity.rs`; they come from the Go implementation on the `go-legacy` branch. The subject-first commands share their implementation.
- Use the native official SDK options, and its untyped `*_raw` methods so that server fields, statuses, and model names the SDK does not model are kept. Pass formats, proxy modes, sitemap modes, search sources and categories, models, and actions through unchanged. Maintain the documented small patches in `vendor/firecrawl`; preserve its attribution and licensing declarations. See `DEPENDENCIES.md`.
- Keep API timeouts in milliseconds distinct from client and polling durations. Validate local schema/actions before any remote operation.
- Keep redirects disabled. Repeat transport failures and HTTP 408, 409 and 5xx three times after 0.5, 1 and 2 seconds, interruptibly, with a deadline per attempt. Never repeat agent creation unless the connection failed. Creation or cancellation can succeed remotely when transport fails; retain uncertainty and job IDs rather than replaying creation.
- Waiting uses native start/status methods and an explicit deadline. A failed or cancelled task fails the waiting command; polling never creates another task.
- Timing, warnings, recovery IDs, and errors belong on stderr. JSON stdout must remain one valid document. JSON is selected by `--json` or several page formats, never by `AGENT`, which only makes it compact. Keep secret values out of help, diagnostics, and evidence.
- Replace regular output files atomically through a temporary file in their directory; new files get umask permissions and existing files keep theirs. Follow symbolic links and write directly to devices. Never create missing parent directories or alter local input files implicitly.
- Generate shell completions into memory before the fallible output write; the native Fish generator can panic when handed a failing writer directly.
- Maintain `skills/firecrawl/SKILL.md` and its references in the same change as any command, argument, option, default, environment, output, or side-effect change. Update metadata and run live interface tests. The skill is a single repository file, not embedded in the executable.

## Verification and boundaries

- For executable behavior changes, add or update meaningful behavioral tests and apply the coverage scope and metrics in the `programming` skill. Record meaningful red/green and actual disabled/restored behavior under `.tmp/`.
- Use local HTTP servers and isolated files for tests. Never use live API credentials or perform paid tasks as a verification shortcut.
- Never publish releases, tags, packages, or production deployments without explicit user authorization. Releases are built by `.github/workflows/release.yml` for pushed `v*` tags; keep its archive names.
- Scope formatting to this project's explicit files; external Git dependencies have separate owners.
- Keep standing project rules here, updating existing rules in place. Keep task history and verification results outside agent instructions.
