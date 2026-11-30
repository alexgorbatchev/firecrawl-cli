---
created_on: 2026-10-14 17:18
last_modified: 2026-11-30 17:00
status: current
---

## `firecrawl scrape <URL>`, `firecrawl page scrape <URL>`, `firecrawl [URL]`

Extract content from one page. A default request asks only for Markdown. One format prints the first non-empty content returned, whatever its name: `markdown`, then `json`, `html`, `rawHtml`, and otherwise the metadata JSON. Use `--json` to read `links`, `summary`, `screenshot` and other fields. Multiple formats or `--json` print document JSON, indented outside agent mode when `--json` is set. Structured-extraction options request JSON extraction without changing what is printed: without `--json`, a page that returns Markdown prints Markdown. Screenshot flags add a format.

| Flag | Type | Default | Contract |
| :--- | :--- | :--- | :--- |
| `--format` | repeated/comma-separated string values | `markdown` | `markdown`, `html`, `rawHtml`, `links`, `screenshot`, `json`, `images`, `summary`, `changeTracking`, `attributes`, `branding`; other names are sent unchanged. |
| `--html` | bool flag | `false` | Select HTML; mutually exclusive with `--format`. |
| `--only-main-content` | optional bool | unset | Use `--only-main-content=false` to include other page content. |
| `--include-tags`, `--exclude-tags` | repeated/comma-separated string values | unset | HTML tag filters. |
| `--wait-for` | uint32 milliseconds | unset | Rendering wait after page load; zero is accepted. |
| `--timeout` | duration | `5m` | Client deadline for this request, such as `30s`; overrides `--request-timeout`. |
| `--timeout-ms` | uint32 milliseconds | unset | Server execution limit, 1000–300000. Client deadline is separately `--request-timeout`. |
| `--mobile` | optional bool | unset | Mobile browser selection. |
| `--skip-tls-verification` | optional bool | unset | Target page certificate-check policy. |
| `--remove-base64-images`, `--block-ads` | optional bool | unset | Embedded image removal and ad blocking. |
| `--proxy` | string | unset | `auto`, `basic`, `stealth`, or another server mode, sent unchanged. |
| `--max-age` | uint32 seconds | unset | Maximum server cache age; zero is accepted. |
| `--store-in-cache`, `--lockdown`, `--redact-pii` | optional bool | unset | Server cache, cached-only fetch, personal-information redaction. |
| `--location-country` | two-letter string | unset | Country is normalized to uppercase. |
| `--location-languages` | repeated/comma-separated string values | unset | Preferred languages. |
| `--json-prompt` | string | unset | Extraction prompt in the JSON format object. |
| `--schema` | inline JSON object value | unset | Extraction schema; mutually exclusive with `--schema-file`. |
| `--schema-file` | path | unset | Read a JSON object schema before API work. |
| `--actions` | JSON array value | unset | Browser actions; mutually exclusive with `--actions-file`. |
| `--actions-file` | path | unset | Read native browser actions from JSON before API work. |
| `--screenshot` | bool flag | `false` | Include a screenshot. |
| `--full-page-screenshot` | bool flag | `false` | Include a screenshot format object with `fullPage:true`. |
| `--output` | path | unset | Atomically save content instead of writing stdout. |
| `--pretty` | bool flag | `false` | Indent human-mode JSON. |
| `--timing` | bool flag | `false` | Print request duration on stderr. |

An optional bool without a value sets true; explicitly set false using `--flag=false`. Unset values defer to server defaults. All listed options have no short aliases. Global options and `--help`/`-h` remain available.

Actions are JSON objects with a `type`, such as `wait`, `screenshot`, `click`, `write`, `press`, `scroll`, `scrape`, `executeJavascript`, `pdf`; for example `[{"type":"wait","milliseconds":1000}]`. They are sent unchanged; a value that is not an array of objects fails before a request. The official [scrape API](https://docs.firecrawl.dev/api-reference/endpoint/scrape) defines action fields and server constraints.

```sh
AGENT=1 firecrawl scrape https://example.com --format json --json-prompt 'Extract prices' --schema '{"type":"object"}'
firecrawl scrape https://example.com --format screenshot --full-page-screenshot --output page.json
```
