//! Explicit, bounded restart of idle local OpenCode roots. Never resubmit a prompt.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::api::schema::{
    AgentStartParams, AgentTarget, EmptyParams, Method, PaneProcessInfoParams, Request,
};

const STEP: Duration = Duration::from_millis(100);

fn request(method: Method) -> io::Result<Value> {
    let client = super::super::target::api_client()?;
    let status = client
        .status_with_timeout(Duration::from_secs(2))
        .map_err(io::Error::other)?;
    if status.protocol != Some(crate::protocol::PROTOCOL_VERSION) {
        return Err(io::Error::other(
            "Herdr server protocol does not match; restart not attempted",
        ));
    }
    client
        .request_value_with_timeout(
            &Request {
                id: "cli:agent:restart-opencode".into(),
                method,
            },
            Duration::from_secs(3),
        )
        .map_err(io::Error::other)
}

fn control(agent: &Value, action: &str) -> io::Result<Value> {
    let marker = agent["tokens"]["opencode_restart"]
        .as_str()
        .ok_or_else(|| {
            io::Error::other(
                "restart integration unavailable; start OpenCode with the new integration first",
            )
        })?;
    let parts: Vec<_> = marker.split(':').collect();
    let port = parts
        .get(1)
        .and_then(|part| part.parse::<u16>().ok())
        .filter(|port| *port != 0)
        .ok_or_else(|| io::Error::other("invalid restart endpoint"))?;
    if parts.len() != 3 {
        return Err(io::Error::other("invalid restart endpoint"));
    }
    let mut stream = TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        Duration::from_secs(2),
    )?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    writeln!(
        stream,
        "{}",
        json!({"action": action, "token": parts[2],
        "pane": agent["pane_id"], "session": agent["agent_session"]["value"]})
    )?;
    let mut line = String::new();
    BufReader::new(stream.take(65536)).read_line(&mut line)?;
    let reply: Value = serde_json::from_str(&line).map_err(io::Error::other)?;
    if reply["ok"] != true {
        return Err(io::Error::other(
            reply["reason"].as_str().unwrap_or("restart refused"),
        ));
    }
    if reply["pid"].as_u64().map(|pid| pid.to_string()).as_deref() != Some(parts[0])
        || reply["session"] != agent["agent_session"]["value"]
    {
        return Err(io::Error::other("restart identity changed"));
    }
    Ok(reply)
}

fn restart(agent: &Value, exit_requested: &mut bool) -> Result<Value, String> {
    let fail = |error: io::Error| error.to_string();
    if agent["agent"] != "opencode"
        || !matches!(agent["agent_status"].as_str(), Some("idle" | "done"))
        || agent["launch_pending"] == true
        || agent["agent_session"]["source"] != "herdr:opencode"
        || agent["agent_session"]["kind"] != "id"
    {
        return Err("not an idle, identified OpenCode root".into());
    }
    let pane = agent["pane_id"].as_str().ok_or("missing pane")?;
    let terminal = agent["terminal_id"].as_str().ok_or("missing terminal")?;
    let session = agent["agent_session"]["value"]
        .as_str()
        .ok_or("missing session")?;
    let name = agent["name"]
        .as_str()
        .ok_or("unnamed instance; use managed agent start first")?;
    let process = request(Method::PaneProcessInfo(PaneProcessInfoParams {
        pane_id: Some(pane.into()),
    }))
    .map_err(fail)?;
    let process = &process["result"]["process_info"];
    let shell = process["shell_pid"]
        .as_u64()
        .and_then(|id| u32::try_from(id).ok())
        .ok_or("missing shell process")?;
    let before = control(agent, "inspect").map_err(fail)?;
    if !process["foreground_processes"]
        .as_array()
        .is_some_and(|processes| processes.iter().any(|p| p["pid"] == before["pid"]))
    {
        return Err("OpenCode is not the verified foreground process".into());
    }
    let args: Vec<String> =
        serde_json::from_value(before["args"].clone()).map_err(|_| "invalid launch arguments")?;
    if args.iter().any(|arg| arg.chars().any(char::is_control)) {
        return Err("unsafe launch arguments".into());
    }
    // The existing Windows shell renderer cannot round-trip these characters
    // in every supported shell (notably cmd's caret/quote and expansion rules).
    // Refuse before exit rather than restart with changed options or a changed cwd.
    #[cfg(windows)]
    if args
        .iter()
        .any(|arg| arg.contains(['%', '!', '^', '&', '|', '<', '>', '(', ')', '"']))
    {
        return Err(
            "Windows restart arguments contain unsupported shell metacharacters; restart manually"
                .into(),
        );
    }
    // Nothing above changes the process. Recheck in its own TUI immediately before exit.
    *exit_requested = true;
    let exiting = control(agent, "exit").map_err(fail)?;
    if exiting != before {
        return Err("exit acknowledged with changed launch context; not relaunched".into());
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let observed = request(Method::PaneGet(crate::api::schema::PaneTarget {
            pane_id: pane.into(),
        }))
        .map_err(fail)?;
        if observed["result"]["pane"]["terminal_id"] != terminal {
            return Err("terminal changed after exit; not relaunched".into());
        }
        if crate::platform::available_pane_shell(shell).is_some() {
            break;
        }
        if Instant::now() >= deadline {
            return Err("exit requested but shell did not return; no kill or retry".into());
        }
        std::thread::sleep(STEP);
    }
    // Reconcile exited managed identity before using the existing launch owner.
    request(Method::AgentGet(AgentTarget {
        target: pane.into(),
    }))
    .map_err(fail)?;
    let started = request(Method::AgentStart(AgentStartParams {
        name: name.into(),
        kind: "opencode".into(),
        pane_id: pane.into(),
        args,
        timeout_ms: Some(30000),
    }))
    .map_err(fail)?;
    if let Some(error) = started.get("error") {
        return Err(format!("stopped, resume failed: {}", error["message"]));
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let resumed = loop {
        let observed = request(Method::AgentGet(AgentTarget {
            target: pane.into(),
        }))
        .map_err(fail)?;
        let agent = &observed["result"]["agent"];
        if agent["terminal_id"] != terminal {
            return Err("terminal changed during resume".into());
        }
        if agent["agent_status"] == "blocked" {
            return Err("resume blocked; inspect the dialog".into());
        }
        if agent["interactive_ready"] == true && agent["agent_session"]["value"] == session {
            break agent.clone();
        }
        if Instant::now() >= deadline {
            return Err("resume readiness deadline exceeded; no retry".into());
        }
        std::thread::sleep(STEP);
    };
    if resumed["agent_session"]["value"] != session {
        return Err("resumed session identity does not match".into());
    }
    let after = control(&resumed, "inspect")
        .map_err(|e| format!("launched, restart verification failed: {e}"))?;
    if after["pid"] == before["pid"]
        || after["cwd"] != before["cwd"]
        || after["args"] != before["args"]
    {
        return Err("new process/cwd/launch options not verified".into());
    }
    Ok(
        json!({"pane": pane, "session": session, "status": "resumed", "old_pid": before["pid"],
        "new_pid": after["pid"], "cwd": after["cwd"], "continuation": "conversation_only_no_prompt_sent"}),
    )
}

pub(super) fn run(args: &[String]) -> io::Result<i32> {
    if super::super::target::is_remote() {
        return Err(io::Error::other(
            "restart-opencode supports local Herdr sessions only",
        ));
    }
    let pause = args.last().is_some_and(|arg| arg == "--pause");
    let args = if pause { &args[..args.len() - 1] } else { args };
    let mut agents = match args {
        [all] if all == "--all" => request(Method::AgentList(EmptyParams::default()))?["result"]
            ["agents"]
            .as_array()
            .cloned(),
        [flag, workspace] if flag == "--workspace" => {
            request(Method::AgentList(EmptyParams::default()))?["result"]["agents"]
                .as_array()
                .map(|agents| {
                    agents
                        .iter()
                        .filter(|a| a["workspace_id"] == workspace.as_str())
                        .cloned()
                        .collect()
                })
        }
        [target] if !target.starts_with('-') => request(Method::AgentGet(AgentTarget {
            target: target.clone(),
        }))?["result"]["agent"]
            .as_object()
            .map(|agent| vec![Value::Object(agent.clone())]),
        _ => {
            return Err(io::Error::other(
                "usage: herdr agent restart-opencode <target> | --workspace ID | --all [--pause]",
            ));
        }
    }
    .ok_or_else(|| io::Error::other("could not resolve requested agents"))?;
    if args.first().is_some_and(|arg| arg.starts_with("--")) {
        agents.retain(|agent| agent["agent"] == "opencode");
    }
    let mut failed = false;
    let deadline = Instant::now() + Duration::from_secs(300);
    println!("OpenCode restart: current local Herdr session only. Idle checks are not atomic; newly starting work can race with normal exit. No prompt replay or queued restart.");
    if agents.is_empty() {
        println!("No matching OpenCode instances. Nothing restarted.");
    }
    for agent in agents {
        let mut exit_requested = false;
        let result = if Instant::now() >= deadline {
            Err("batch deadline reached; not attempted".into())
        } else {
            restart(&agent, &mut exit_requested)
        };
        let report = match result {
            Ok(report) => report,
            Err(reason) => {
                failed = true;
                json!({"pane": agent["pane_id"], "session": agent["agent_session"]["value"],
                "status": if exit_requested { "failed" } else if agent["agent_status"] == "blocked" { "blocked" } else { "skipped" }, "reason": reason})
            }
        };
        println!("{report}");
    }
    if pause {
        println!("Press Enter to close this result (or close the popup).");
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
    }
    Ok(i32::from(failed))
}
