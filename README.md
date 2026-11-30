`firecrawl` retrieves page content, discovers website links, searches the web, and manages autonomous Firecrawl jobs for terminal users and automation.

# What It Does

- **Page content:** Requests Markdown, HTML, links, screenshots, and structured extraction, with browser actions and page filters.
- **Site discovery:** Maps URLs and optionally includes their titles and descriptions.
- **Search:** Retrieves web, news, and image results, optionally with scraped page content.
- **Jobs:** Starts, inspects, and cancels autonomous tasks, with explicit waiting and credit budgets.
- **Automation:** Returns JSON with `--json` and saves results atomically when requested.

# How It Works

- Configure a Firecrawl API endpoint and, when required, an API key.
- Choose `scrape`, `map`, `search`, or `agent`.
- The endpoint fetches or discovers the requested content; results go to stdout or the selected output file.
- `agent <PROMPT>` waits for its result. `agent create` returns a job ID immediately; add `--wait` to poll that same job.

# How it Really Works

- Requests use the configured endpoint's `/v2` API. The server performs website access and may consume credits; `--max-credits` sets a budget for autonomous tasks.
- There is no local configuration file or cache. Page-cache options control the server's cache. Schema and browser-action files are read before remote work.
- One page format prints the first non-empty content returned, in the order Markdown, JSON, HTML, raw HTML, and otherwise the metadata. `--schema` and `--json-prompt` do not count as another format. Multiple formats or `--json` return JSON. With `AGENT=1`, JSON stays compact even with `--pretty`.
- Results go to stdout; warnings, timing, recovery IDs and errors go to stderr. Output files replace their destination atomically and keep its permissions; their parent directory must already exist.
- Client deadlines use durations such as `30s`. Endpoint timeouts use milliseconds. `agent --timeout` and `agent create --wait-timeout` bound the complete polling stage after creation.
- Requests that fail in transport or with HTTP 408, 409 or 5xx are repeated up to three times, after 0.5, 1 and 2 seconds, with a new deadline for each attempt. Agent creation is repeated only when the server could not be reached. Redirects are disabled. If creation or cancellation loses its response, the remote operation can still have succeeded. Inspect server activity or the known job ID before retrying. Interrupting a wait does not cancel the remote job.
- Exit 0 means success, exit 1 means validation, API, timeout, failed waiting task, or output failure; exit 130 means local cancellation. Inspecting a failed task still succeeds when its status is retrieved successfully.

# Installation

Download the archive for your platform from [GitHub Releases](https://github.com/alexgorbatchev/firecrawl-cli/releases), such as `firecrawl_1.1.0_linux_amd64.tar.gz`, and put the `firecrawl` executable on `PATH`. Releases cover Linux, macOS, and Windows on amd64 and arm64. Contributor build instructions are in [AGENTS.md](AGENTS.md).

The last revision of the earlier Go implementation is on the `go-legacy` branch.

# Setup

- Set `FIRECRAWL_API_URL` to a [Firecrawl Cloud](https://docs.firecrawl.dev/introduction) or [self-hosted](https://docs.firecrawl.dev/contributing/self-host) endpoint, such as `https://api.firecrawl.dev`. Pass `--api-url` to override it.
- Set `FIRECRAWL_API_KEY` when the endpoint requires authentication. Self-hosted and keyless-capable endpoints can omit it; the server enforces access limits.

# Quick Start

```sh
firecrawl https://example.com
firecrawl scrape https://example.com --format markdown --output example.md
firecrawl map https://example.com
firecrawl search 'Rust HTTP clients' --scrape --json
firecrawl agent 'Extract product prices' --urls https://example.com --max-credits 10
firecrawl --version
firecrawl skill
```

Sample Output, from the local map fixture:

```text
https://example.com/a
```

| Command | Same as |
| :--- | :--- |
| `firecrawl <URL>`, `firecrawl scrape <URL>` | `firecrawl page scrape <URL>` |
| `firecrawl map <URL>` | `firecrawl site map <URL>` |
| `firecrawl search <QUERY>` | `firecrawl web search <QUERY>` |
| `firecrawl agent <PROMPT>` | `firecrawl agent create <PROMPT> --wait` |
| `firecrawl agent <JOB_ID> --status` | `firecrawl agent status <JOB_ID>` |
| `firecrawl agent <JOB_ID> --cancel` | `firecrawl agent cancel <JOB_ID>` |

Use a job ID with `firecrawl agent status <JOB_ID>` or `firecrawl agent cancel <JOB_ID>`. Read the complete [usage guide](skills/firecrawl/SKILL.md) for request details, recovery and generated help commands.

# Options & Flags

Global options apply to domain commands. Flags have no short alias unless listed. Booleans accept `--flag` for true, or `--flag=true` and `--flag=false`. Empty environment variables count as unset. Unset endpoint options are not sent, so the server chooses their values.

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--api-url <URL>` | — | `FIRECRAWL_API_URL`, otherwise unset | API base URL, required for remote operations. |
| `--api-key <KEY>` | — | `FIRECRAWL_API_KEY`, otherwise unset | Authentication, when required by the server. |
| `--request-timeout <DURATION>` | — | `5m` | Positive client deadline per request. |
| `--json` | — | `false` | Return JSON. |
| `--help` | `-h` | `false` | Print current command help offline. |
| `--version` | — | — | Print the raw version offline and return immediately when encountered; trailing commands are not executed. |

`firecrawl <URL>`, `firecrawl scrape <URL>` and `firecrawl page scrape <URL>`. A URL without a scheme is accepted after `scrape`.

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--format <FORMAT>` | — | `markdown` | Repeat or separate formats with commas; see the page reference for accepted names. |
| `--html` | — | `false` | Select HTML; conflicts with `--format`. |
| `--only-main-content[=BOOL]` | — | unset | Include only main page content, or with `=false` all of it. |
| `--include-tags <TAGS>`, `--exclude-tags <TAGS>` | — | unset | Repeated or comma-separated tag filters. |
| `--wait-for <MS>` | — | unset | Rendering delay in milliseconds. |
| `--timeout <DURATION>` | — | `5m` | Client deadline, like `--request-timeout`. |
| `--timeout-ms <MS>` | — | unset | Server scrape timeout, 1000–300000 ms. |
| `--mobile[=BOOL]` | — | unset | Select mobile browser behavior. |
| `--skip-tls-verification[=BOOL]` | — | unset | Set target-page certificate checking. |
| `--remove-base64-images[=BOOL]`, `--block-ads[=BOOL]` | — | unset | Set image removal and ad blocking. |
| `--proxy <MODE>` | — | unset | Server proxy mode, such as `auto`, `basic`, or `stealth`. |
| `--max-age <SECONDS>` | — | unset | Maximum server cache age. |
| `--store-in-cache[=BOOL]`, `--lockdown[=BOOL]`, `--redact-pii[=BOOL]` | — | unset | Server caching, cached-only requests, and personal-data redaction. |
| `--location-country <CODE>`, `--location-languages <LANGUAGES>` | — | unset | Two-letter country and preferred languages. |
| `--json-prompt <TEXT>` | — | unset | Describe structured extraction. |
| `--schema <JSON>`, `--schema-file <PATH>` | — | unset | Inline or file JSON object; mutually exclusive. |
| `--actions <JSON>`, `--actions-file <PATH>` | — | unset | Inline or file browser-action array; mutually exclusive. |
| `--screenshot`, `--full-page-screenshot` | — | `false` | Include a normal or full-page screenshot. |
| `--output <PATH>` | — | unset | Atomically save the result instead of stdout. |
| `--pretty` | — | `false` | Indent JSON in human mode. |
| `--timing` | — | `false` | Print request duration on stderr. |

`firecrawl map <URL>` and `firecrawl site map <URL>`

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--search <TEXT>` | — | unset | Filter discovered links. |
| `--sitemap <MODE>` | — | unset | `skip`, `include`, `only`, or another value the server accepts. |
| `--include-subdomains[=BOOL]`, `--ignore-query-parameters[=BOOL]` | — | unset | Include subdomains and ignore query strings when deduplicating. |
| `--limit <COUNT>` | — | unset | Maximum links, 1–100000. |
| `--timeout-ms <MS>` | — | unset | Positive server timeout in milliseconds. |
| `--timeout <SECONDS>` | — | unset | The same timeout in seconds. |
| `--wait` | — | `false` | Accepted; mapping always waits. |
| `--location-country <CODE>`, `--location-languages <LANGUAGES>` | — | unset | Country and preferred languages. |
| `--detailed` | — | `false` | Include titles and descriptions in human output. |
| `--output <PATH>` | — | unset | Atomically save the result. |
| `--pretty` | — | `false` | Indent human-mode JSON. |

`firecrawl search <QUERY>` and `firecrawl web search <QUERY>`

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--limit <COUNT>` | — | unset | Results per source, 1–100. |
| `--sources <SOURCES>` | — | server default | `web`, `images`, `news`; repeat or separate with commas. |
| `--categories <CATEGORIES>` | — | unset | `github`, `research`, `pdf`, `developer`; developer is a separate index and cannot be combined with other categories. |
| `--tbs <FILTER>` | — | unset | Time filter such as `qdr:w`. |
| `--location <TEXT>` | — | unset | Geographic search location. |
| `--country <CODE>` | — | unset | Two-letter country. |
| `--timeout-ms <MS>`, `--timeout <MS>` | — | unset | Server search timeout. |
| `--ignore-invalid-urls[=BOOL]` | — | unset | Filter invalid URLs. |
| `--scrape` | — | `false` | Extract result content. |
| `--scrape-formats <FORMATS>` | — | `markdown` when scraping | Repeated or comma-separated page formats; requires `--scrape`. |
| `--scrape-only-main-content[=BOOL]` | — | `true` | Main-content selection when scraping. |
| `--output <PATH>` | — | unset | Atomically save the result. |
| `--pretty` | — | `false` | Indent human-mode JSON. |

`firecrawl agent <PROMPT|JOB_ID>` accepts the task flags of `agent create` below, and these:

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--status` | — | `false` | Print the status of the job ID. |
| `--cancel` | — | `false` | Cancel the job ID. |
| `--wait` | — | `false` | Accepted; a prompt always waits. |
| `--poll-interval <SECONDS>` | — | `5` | Time between status requests. |
| `--timeout <SECONDS>` | — | `0` | Total wait; `0` means 300. |

`firecrawl agent create <PROMPT>`

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--urls <URLS>` | — | unset | Repeated or comma-separated starting URLs. |
| `--schema <JSON>`, `--schema-file <PATH>` | — | unset | Inline or file JSON object; mutually exclusive. |
| `--max-credits <COUNT>` | — | unset | Positive task credit budget. |
| `--strict-constrain-to-urls[=BOOL]` | — | unset | Constrain exploration; requires `--urls`. |
| `--model <MODEL>` | — | unset | Server model name, such as `spark-2`. |
| `--webhook <URL_OR_JSON>` | — | unset | Notification URL or native webhook object. |
| `--wait` | — | `false` | Poll the created task. |
| `--poll-interval <DURATION>` | — | `5s` | Positive interval between status requests. |
| `--wait-timeout <DURATION>` | — | `5m` | Positive total polling deadline. |
| `--output <PATH>` | — | unset | Atomically save the result. |
| `--pretty` | — | `false` | Indent human-mode JSON. |

`firecrawl agent status <JOB_ID>` and `firecrawl agent cancel <JOB_ID>` each accept:

| Flag | Short | Default | Description |
| :--- | :--- | :--- | :--- |
| `--output <PATH>` | — | unset | Atomically save the result. |
| `--pretty` | — | `false` | Indent human-mode JSON. |

`firecrawl completion <SHELL>` generates Bash, Zsh, Fish, PowerShell or Elvish completions offline. `firecrawl skill` prints the Skills CLI install command and source skill URL offline.

# License

[MIT](LICENSE), Alex Gorbatchev; upstream SDK attribution and licensing declarations are retained in [DEPENDENCIES.md](DEPENDENCIES.md).
