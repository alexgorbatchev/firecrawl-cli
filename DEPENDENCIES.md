---
created_on: 2026-10-14 17:18
last_modified: 2026-11-30 15:00
status: current
---

# Dependencies and source contracts

The source CLI is [alexgorbatchev/firecrawl-cli](https://github.com/alexgorbatchev/firecrawl-cli), MIT, copyright 2026 Alex Gorbatchev. Its pinned Go SDK is `github.com/firecrawl/firecrawl/apps/go-sdk` v1.7.1.

| Go dependency or functionality | Rust replacement |
| :--- | :--- |
| Official Firecrawl Go SDK | Official `firecrawl` 2.22.0, consumed through native options and untyped client methods. |
| Cobra/pflag | Clap 4.6 through `cli-command-kit`; native typed validation and completion generation. |
| HTTP client and operation context | Reqwest 0.13 and Tokio deadlines/cancellation. |
| JSON and file output | Serde JSON and same-directory `tempfile` atomic persistence. |
| Duration flags | `humantime` duration parsing. |

## Native SDK patches

`vendor/firecrawl` contains the official crates.io 2.22.0 source, Cargo metadata and README. Its package metadata and README declare MIT. Cargo attributes Gergő Móricz, sanix-darker and kkharji. The distributed crate and current upstream Rust SDK directory contain no standalone LICENSE file; retain the actual upstream declarations and attribution rather than substituting the repository root's AGPL license for the explicitly MIT-declared Rust package. The pinned Go SDK's standalone LICENSE is AGPL-3.0 despite this CLI's MIT license; it is not copied into the Rust implementation.

The maintained corrections are native API changes, not a request-translation facade:

- `src/client.rs`: consuming `with_http_client` supplies the native Reqwest client with explicit redirect/retry/timeout policies; a non-2xx response cannot become success merely because its JSON has a success-shaped schema.
- `src/types.rs`: native `Format::JsonWithOptions` and `Format::ScreenshotWithOptions` serialize per-format objects and deserialize those objects; their option types gain equality derives. Screenshot browser actions use the API's `fullPage` field. Native `SearchCategory::Developer` names the current documented repository/documentation index category.
- `src/raw.rs`: untyped `scrape_raw`, `map_raw`, `search_raw`, `start_agent_raw`, `get_agent_status_raw` and `cancel_agent_raw` send the native options and return the server's JSON whole; HTTP failures carry the server's error message.
- `src/types.rs`: `Other` variants on `Format`, `Action`, `ProxyType`, `SitemapMode`, `SearchSource`, `SearchCategory` and `AgentModel` pass values through unchanged; these enums are no longer `Copy`.
- `Cargo.toml`: Reqwest 0.13 with Rustls and no default features, and `thiserror` 2.
- `src/agent.rs`: serialize `strict_constrain_to_urls` as `strictConstrainToURLs`.
- `src/search.rs`: retain native response `id`, `creditsUsed`, and plural `warnings` fields rather than discarding them.

Real local HTTP regressions validate the actual bytes received by the endpoint. API references: [scrape](https://docs.firecrawl.dev/api-reference/endpoint/scrape), [map](https://docs.firecrawl.dev/api-reference/endpoint/map), [search](https://docs.firecrawl.dev/api-reference/endpoint/search), [agent](https://docs.firecrawl.dev/api-reference/endpoint/agent).

## Behavior corrections

The Go commands `scrape`, `map`, `search`, `agent` and the direct-URL shortcut keep their names, flags, output text and JSON shapes. `page scrape`, `site map`, `web search` and `agent create/status/cancel` are subject-first forms; `agent create` returns the job ID without waiting.

Source handlers ignore full-page screenshots, search country/timeout, and agent poll/timeout flags. Rust applies them through native API fields and an explicit polling workflow. `agent <PROMPT>` always waits, as in Go. `--request-timeout`, and `--timeout` on page commands, is a client deadline; `--timeout-ms` is an endpoint timeout. `map --timeout` is in seconds and is sent as milliseconds, where the source sent the number of seconds as milliseconds. Results go to stdout; the source wrote them to stderr. A waiting task that fails exits 1 after printing its status, where the source exited 0.

Single-format output selects the requested field, rather than an unrelated Markdown field returned alongside it. Timing always uses stderr. Cancel honors `--output`. Schema/action inline and file inputs are mutually exclusive. Output is atomically replaced. Limits are validated before requests; documented CLI defaults of 100 map links and five search results are explicitly sent rather than silently adopting changing server defaults.

The server defines which formats, proxy modes, sitemap modes, sources, categories and models it accepts, so the CLI sends them unchanged. It checks only that `developer`, a separate index, is not combined with other categories. The server's [notice middleware](https://github.com/firecrawl/firecrawl/blob/main/apps/api/src/lib/deprecations.ts) adds string-array `warnings`; these are retained and displayed.

Coverage gates measure this package's `src/` source. The complete vendored third-party SDK is excluded from that package percentage; its unchanged endpoints are outside this CLI's scope. Local HTTP tests cover patched native behavior, and the SDK's own unit suite is run separately. The unfiltered first report is retained in `.tmp/coverage-first.json`.

Live Firecrawl behavior and non-Linux runtime behavior require separate verification; local fixtures establish request/response contracts only.
