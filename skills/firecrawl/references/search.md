---
created_on: 2026-10-14 17:18
last_modified: 2026-11-30 17:00
status: current
---

## `firecrawl search <QUERY>`, `firecrawl web search <QUERY>`

Search with one nonblank query of at most 500 Unicode characters. Output shows numbered Web/News/Image results with URLs and snippets, and the length of scraped Markdown; use `--json` for scraped content. Empty results print `No search results found.`. `--json` returns `{web,news,images}` with every result field, plus `id`, `creditsUsed`, `warning` and `warnings` when returned by the server. Both warning forms also print on stderr.

| Flag | Type | Default | Contract |
| :--- | :--- | :--- | :--- |
| `--limit` | uint32 integer | unset | 1–100 results per source. |
| `--sources` | repeated/comma-separated string | unset | `web`, `images`, `news`; sent unchanged. |
| `--categories` | repeated/comma-separated string | unset | `github`, `research`, `pdf`, `developer`; sent unchanged. Developer cannot be combined with other categories. |
| `--tbs` | string | unset | Time restriction, such as `qdr:d`, `qdr:w`. |
| `--location` | string | unset | Geographic search location. |
| `--country` | two-letter string | unset | Country normalized to uppercase. |
| `--timeout-ms` | positive uint32 milliseconds | unset | Server search timeout. |
| `--timeout` | uint32 milliseconds | unset | The same timeout; conflicts with `--timeout-ms`. |
| `--ignore-invalid-urls` | optional bool | unset | Filter invalid URLs. |
| `--scrape` | bool flag | `false` | Read content from search results. |
| `--scrape-formats` | repeated/comma-separated string values | `markdown` when scraping | Requires `--scrape`; accepts the page scrape format names. |
| `--scrape-only-main-content` | optional bool | `true` | Applied when `--scrape` is selected. |
| `--output` | path | unset | Atomic result output file. |
| `--pretty` | bool flag | `false` | Indent human-mode JSON. |

Optional booleans accept no value for true or `--flag=false`. All listed options have no short aliases. Unset options are not sent; the server chooses. Global options and `--help`/`-h` remain available. `developer` searches the separate repository/documentation index. Firecrawl Cloud removed the `github` category in November 2026; self-hosted servers may still accept it.
