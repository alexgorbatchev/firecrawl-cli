use crate::{ApiError, args, options, output};
use anyhow::{Context, Result, ensure};
use cli_command_kit::{Mode, clap::ArgMatches};
use firecrawl::Client;
use serde_json::Value;
use std::{future::Future, io::Write, time::Duration};
use tokio_util::sync::CancellationToken;

const RETRIES: u32 = 3;
const FIRST_DELAY: Duration = Duration::from_millis(500);

/// Whether a request can be sent again after a failure.
#[derive(Clone, Copy)]
enum Replay {
    /// Repeating the request has no further effect.
    Any,
    /// The request starts work, so only one that never reached the server repeats.
    Undelivered,
}

impl Replay {
    fn allows(self, error: &firecrawl::FirecrawlError) -> bool {
        use firecrawl::FirecrawlError::{HttpError, HttpRequestFailed, ResponseParseErrorText};
        match (self, error) {
            (Self::Undelivered, HttpError(_, error)) => error.is_connect(),
            (Self::Undelivered, _) => false,
            (Self::Any, HttpError(_, error)) => !error.is_builder(),
            (Self::Any, ResponseParseErrorText(_)) => true,
            (Self::Any, HttpRequestFailed(_, status, _)) => {
                matches!(status, 408 | 409) || *status >= 500
            }
            (Self::Any, _) => false,
        }
    }
}

/// Sends a request under a deadline for each attempt, repeating transport
/// failures and transient statuses with doubling delays.
async fn request<T, F>(
    timeout: Duration,
    cancel: &CancellationToken,
    replay: Replay,
    send: impl Fn() -> F,
) -> Result<T>
where
    F: Future<Output = Result<T, firecrawl::FirecrawlError>>,
{
    let mut attempt = 0;
    loop {
        let outcome = tokio::select! {
            biased;
            _ = cancel.cancelled() => return Err(ApiError::Cancelled.into()),
            result = tokio::time::timeout(timeout, send()) => result,
        };
        let (repeat, error) = match outcome {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(error)) => (replay.allows(&error), error.into()),
            Err(_) => (matches!(replay, Replay::Any), ApiError::Timeout.into()),
        };
        if !repeat || attempt == RETRIES {
            return Err(error);
        }
        tokio::select! {
            biased;
            _ = cancel.cancelled() => return Err(ApiError::Cancelled.into()),
            _ = tokio::time::sleep(FIRST_DELAY * 2_u32.pow(attempt)) => {}
        }
        attempt += 1;
    }
}

fn client(args: &ArgMatches, timeout: Duration) -> Result<Client> {
    let setting = |name| {
        args.get_one::<String>(name)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
    };
    let api_url = setting("api-url").context("set --api-url or FIRECRAWL_API_URL")?;
    let key = setting("api-key");
    if let Some(key) = key {
        reqwest::header::HeaderValue::from_str(&format!("Bearer {key}"))
            .map_err(|_| anyhow::anyhow!("API key contains invalid header characters"))?;
    }
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(timeout)
        .build()?;
    Ok(Client::new_selfhosted(api_url, key)
        .context("creating Firecrawl client")?
        .with_http_client(http))
}

fn text<'a>(value: &'a Value, name: &str) -> Option<&'a str> {
    value.get(name).and_then(Value::as_str)
}

fn accepted(status: &Value) -> bool {
    status.get("success") != Some(&Value::Bool(false))
}

/// Polls until the task reaches a terminal state, which can be a failure.
async fn wait(
    client: &Client,
    id: &str,
    poll: Duration,
    deadline: Duration,
    timeout: Duration,
    cancel: &CancellationToken,
) -> Result<Value> {
    let workflow = async {
        loop {
            let status = request(timeout, cancel, Replay::Any, || {
                client.get_agent_status_raw(id)
            })
            .await?;
            if matches!(
                text(&status, "status"),
                Some("completed" | "failed" | "cancelled")
            ) {
                return Ok(status);
            }
            ensure!(
                accepted(&status),
                "status request failed: {}",
                text(&status, "error").unwrap_or("no error details")
            );
            tokio::select! {
                biased;
                _ = cancel.cancelled() => return Err(ApiError::Cancelled.into()),
                _ = tokio::time::sleep(poll) => {}
            }
        }
    };
    tokio::time::timeout(deadline, workflow)
        .await
        .map_err(|_| ApiError::Timeout)?
}

/// A finished task is a success only when it completed.
fn completed(status: &Value) -> Result<()> {
    let state = text(status, "status").unwrap_or_default();
    ensure!(
        state == "completed" && accepted(status),
        "agent task {state}: {}",
        text(status, "error").unwrap_or("no error details")
    );
    Ok(())
}

async fn start(
    client: &Client,
    options: &firecrawl::AgentOptions,
    timeout: Duration,
    cancel: &CancellationToken,
) -> Result<(String, Value)> {
    let task = request(timeout, cancel, Replay::Undelivered, || client.start_agent_raw(options))
        .await
        .context("agent creation did not produce a confirmed job ID; the server may have created a task; inspect the server before retrying")?;
    let id = text(&task, "id").unwrap_or_default().to_owned();
    ensure!(
        !id.is_empty(),
        "agent creation failed: {}",
        text(&task, "error").unwrap_or("no task ID")
    );
    Ok((id, task))
}

async fn cancel_task(
    client: &Client,
    id: &str,
    timeout: Duration,
    cancel: &CancellationToken,
) -> Result<()> {
    let response = request(timeout, cancel, Replay::Any, || client.cancel_agent_raw(id))
        .await
        .with_context(|| {
            format!("cancellation of job {id} is unconfirmed; inspect its status before retrying")
        })?;
    ensure!(
        response.get("success") == Some(&Value::Bool(true)),
        "server did not confirm cancellation of job {id}"
    );
    Ok(())
}

pub async fn perform(
    matches: &ArgMatches,
    destination: &mut impl Write,
    diagnostics: &mut impl Write,
    mode: Mode,
    cancel: &CancellationToken,
) -> Result<()> {
    if cli_command_kit::write_skill(
        &args::command(),
        matches,
        &args::help_options(),
        destination,
    )? {
        return Ok(());
    }
    let mut path = Vec::new();
    let mut args = matches;
    while let Some((name, child)) = args.subcommand() {
        path.push(name);
        args = child;
    }
    if let ["completion", shell] = path[..] {
        let shell: clap_complete::Shell = shell.parse().expect("validated completion shell");
        let mut bytes = Vec::new();
        clap_complete::generate(shell, &mut crate::command(), "firecrawl", &mut bytes);
        destination.write_all(&bytes)?;
        return Ok(());
    }
    if cancel.is_cancelled() {
        return Err(ApiError::Cancelled.into());
    }
    let mut timeout = *matches.get_one::<Duration>("request-timeout").unwrap();
    let as_json = matches.get_flag("json");
    let human = mode != Mode::Agent;
    let pretty = human && args.try_get_one::<bool>("pretty").ok().flatten() == Some(&true);
    // Prepare and validate local input before client creation or any remote mutation.
    let result = match path[..] {
        [] | ["scrape"] | ["page", "scrape"] => {
            if let Some(deadline) = args.get_one::<Duration>("timeout")
                && !deadline.is_zero()
            {
                timeout = *deadline;
            }
            let (options, several) = options::scrape(args)?;
            let client = client(matches, timeout)?;
            let started = std::time::Instant::now();
            let response = request(timeout, cancel, Replay::Any, || {
                client.scrape_raw(args.get_one::<String>("URL").unwrap(), &options)
            })
            .await?;
            if args.get_flag("timing") {
                writeln!(
                    diagnostics,
                    "Duration: {}",
                    humantime::format_duration(started.elapsed())
                )?;
            }
            let document = response.get("data").unwrap_or(&response);
            for source in [&response, document] {
                output::warning(text(source, "warning"), diagnostics, mode)?;
                if std::ptr::eq(document, &response) {
                    break;
                }
            }
            output::document(document, several, as_json, human, pretty)?
        }
        ["map"] | ["site", "map"] => {
            let options = options::map(args)?;
            let client = client(matches, timeout)?;
            let response = request(timeout, cancel, Replay::Any, || {
                client.map_raw(args.get_one::<String>("URL").unwrap(), &options)
            })
            .await?;
            output::warning(text(&response, "warning"), diagnostics, mode)?;
            let data = output::map_data(&response)?;
            if as_json {
                output::json(&data, pretty)?
            } else {
                output::map(&data, args.get_flag("detailed"))
            }
        }
        ["search"] | ["web", "search"] => {
            let options = options::search(args)?;
            let client = client(matches, timeout)?;
            let response = request(timeout, cancel, Replay::Any, || {
                client.search_raw(args.get_one::<String>("QUERY").unwrap(), &options)
            })
            .await?;
            output::warning(text(&response, "warning"), diagnostics, mode)?;
            let warnings = response.get("warnings").and_then(Value::as_array);
            for warning in warnings.into_iter().flatten() {
                output::warning(warning.as_str(), diagnostics, mode)?;
            }
            let data = output::search_data(&response)?;
            if as_json {
                output::json(&data, pretty)?
            } else {
                output::search(&data)
            }
        }
        ["agent"] if args.get_flag("cancel") => {
            let client = client(matches, timeout)?;
            let id = args::job_id(args.get_one::<String>("PROMPT").unwrap())
                .map_err(anyhow::Error::msg)?;
            cancel_task(&client, &id, timeout, cancel).await?;
            output::json(&cancelled(&id), human)?
        }
        ["agent"] if args.get_flag("status") => {
            let client = client(matches, timeout)?;
            let id = args::job_id(args.get_one::<String>("PROMPT").unwrap())
                .map_err(anyhow::Error::msg)?;
            let status = request(timeout, cancel, Replay::Any, || {
                client.get_agent_status_raw(&id)
            })
            .await?;
            output::agent(&status, as_json, human)?
        }
        ["agent"] => {
            let options = options::agent(args)?;
            let poll = Duration::from_secs((*args.get_one::<u32>("poll-interval").unwrap()).into());
            let deadline = match *args.get_one::<u32>("timeout").unwrap() {
                0 => Duration::from_secs(300),
                seconds => Duration::from_secs(seconds.into()),
            };
            let client = client(matches, timeout)?;
            let (id, _) = start(&client, &options, timeout, cancel).await?;
            writeln!(diagnostics, "Job: {id}")?;
            let status = wait(&client, &id, poll, deadline, timeout, cancel)
                .await
                .with_context(|| waiting(&id))?;
            // A failed task's details are still its result.
            output::emit(args, &output::agent(&status, as_json, human)?, destination)?;
            return completed(&status);
        }
        ["agent", "create"] => {
            let options = options::agent(args)?;
            let client = client(matches, timeout)?;
            let (id, task) = start(&client, &options, timeout, cancel).await?;
            if args.get_flag("wait") {
                writeln!(diagnostics, "Job: {id}")?;
                let poll = *args.get_one::<Duration>("poll-interval").unwrap();
                let deadline = *args.get_one::<Duration>("wait-timeout").unwrap();
                let status = wait(&client, &id, poll, deadline, timeout, cancel)
                    .await
                    .and_then(|status| completed(&status).map(|()| status))
                    .with_context(|| waiting(&id))?;
                output::agent(&status, as_json, human)?
            } else if as_json {
                output::json(&task, pretty)?
            } else {
                format!("Job: {id}")
            }
        }
        ["agent", "status"] => {
            let client = client(matches, timeout)?;
            let id = args.get_one::<String>("JOB_ID").unwrap();
            let status = request(timeout, cancel, Replay::Any, || {
                client.get_agent_status_raw(id)
            })
            .await?;
            ensure!(
                accepted(&status),
                "status request failed: {}",
                text(&status, "error").unwrap_or("no error details")
            );
            output::agent(&status, as_json, human)?
        }
        ["agent", "cancel"] => {
            let client = client(matches, timeout)?;
            let id = args.get_one::<String>("JOB_ID").unwrap();
            cancel_task(&client, id, timeout, cancel).await?;
            if as_json {
                output::json(&cancelled(id), pretty)?
            } else {
                format!("Cancelled job {id}")
            }
        }
        _ => unreachable!("validated command tree"),
    };
    output::emit(args, &result, destination)
}

fn cancelled(id: &str) -> Value {
    serde_json::json!({"success":true,"id":id,"cancelled":true})
}

fn waiting(id: &str) -> String {
    format!("waiting for job {id}; use agent status to inspect it")
}
