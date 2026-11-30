---
created_on: 2026-10-14 17:18
last_modified: 2026-11-30 17:00
status: current
---

## `firecrawl map <URL>`, `firecrawl site map <URL>`

Discover a site's links synchronously. Output lists URLs, or `No URLs discovered.`; `--detailed` appends ` (Title: T) - DESCRIPTION`. `--json` returns `{links,warning?}` with every link as an object.

| Flag | Type | Default | Contract |
| :--- | :--- | :--- | :--- |
| `--search` | string | unset | Query to filter discovered links. |
| `--sitemap` | string | unset | `skip`, `include`, `only`; sent unchanged. |
| `--include-subdomains` | optional bool | unset | Include subdomain links. |
| `--ignore-query-parameters` | optional bool | unset | Deduplicate without query strings. |
| `--limit` | uint32 integer | unset | 1–100000 links. |
| `--timeout-ms` | positive uint32 milliseconds | unset | Server mapping limit in milliseconds. |
| `--timeout` | uint32 seconds | unset | The same limit in seconds; conflicts with `--timeout-ms`. |
| `--wait` | bool flag | `false` | Accepted; mapping always waits. |
| `--location-country` | two-letter string | unset | Country normalized to uppercase. |
| `--location-languages` | repeated/comma-separated string values | unset | Preferred languages. |
| `--detailed` | bool flag | `false` | Include human-readable title/description details. |
| `--output` | path | unset | Atomic result output file. |
| `--pretty` | bool flag | `false` | Indent human-mode JSON. |

Optional booleans accept no value for true or `--flag=false`. All listed options have no short aliases. Unset options are not sent; the server chooses. Global options and `--help`/`-h` remain available.
