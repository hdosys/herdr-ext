//! Bounded per-agent control. Selection, restart sequencing and presentation belong to callers.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::{json, Value};

use crate::api::schema::{AgentTarget, Method, PaneProcessInfoParams, Request};

fn request(method: Method) -> io::Result<Value> {
    let client = super::super::target::api_client()?;
    let status = client
        .status_with_timeout(Duration::from_secs(2))
        .map_err(io::Error::other)?;
    if status.protocol != Some(crate::protocol::PROTOCOL_VERSION) {
        return Err(io::Error::other("Herdr server protocol does not match"));
    }
    let response = client
        .request_value_with_timeout(
            &Request {
                id: "cli:agent:control".into(),
                method,
            },
            Duration::from_secs(3),
        )
        .map_err(io::Error::other)?;
    if let Some(error) = response.get("error") {
        return Err(io::Error::other(
            error["message"]
                .as_str()
                .unwrap_or("agent inspection failed"),
        ));
    }
    Ok(response)
}

fn control(agent: &Value, action: &str) -> io::Result<Value> {
    let marker = agent["tokens"]["opencode_control"]
        .as_str()
        .ok_or_else(|| io::Error::other("agent control integration unavailable"))?;
    let parts: Vec<_> = marker.split(':').collect();
    let port = parts
        .get(1)
        .and_then(|part| part.parse::<u16>().ok())
        .filter(|port| *port != 0)
        .ok_or_else(|| io::Error::other("invalid agent control endpoint"))?;
    if parts.len() != 3 {
        return Err(io::Error::other("invalid agent control endpoint"));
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
        json!({"action":action, "token":parts[2],
        "pane":agent["pane_id"], "session":agent["agent_session"]["value"]})
    )?;
    let mut line = String::new();
    BufReader::new(stream.take(65536)).read_line(&mut line)?;
    let reply: Value = serde_json::from_str(&line).map_err(io::Error::other)?;
    if reply["ok"] != true {
        return Err(io::Error::other(
            reply["reason"].as_str().unwrap_or("agent control refused"),
        ));
    }
    if reply["pid"].as_u64().map(|pid| pid.to_string()).as_deref() != Some(parts[0])
        || reply["session"] != agent["agent_session"]["value"]
    {
        return Err(io::Error::other("agent control identity changed"));
    }
    Ok(reply)
}

pub(super) fn run(args: &[String], exit: bool) -> io::Result<i32> {
    if super::super::target::is_remote() {
        return Err(io::Error::other(
            "agent context and exit controls support local Herdr sessions only",
        ));
    }
    if args.len() != if exit { 7 } else { 1 } {
        return Err(io::Error::other(if exit {
            "usage: herdr agent request-exit TARGET --expect-pid PID --expect-session SID --expect-terminal TERMINAL"
        } else {
            "usage: herdr agent resume-context TARGET"
        }));
    }
    let (mut expected_pid, mut expected_session, mut expected_terminal) = (None, None, None);
    if exit {
        for pair in args[1..].chunks_exact(2) {
            match pair[0].as_str() {
                "--expect-pid" if expected_pid.is_none() => {
                    expected_pid = pair[1].parse::<u32>().ok().filter(|pid| *pid != 0);
                    if expected_pid.is_none() {
                        return Err(io::Error::other(
                            "expected PID must be a positive process id",
                        ));
                    }
                }
                "--expect-session" if expected_session.is_none() => {
                    expected_session = Some(pair[1].as_str())
                }
                "--expect-terminal" if expected_terminal.is_none() => {
                    expected_terminal = Some(pair[1].as_str())
                }
                _ => return Err(io::Error::other("unknown or duplicate expected identity")),
            }
        }
        if expected_pid.is_none() || expected_session.is_none() || expected_terminal.is_none() {
            return Err(io::Error::other(
                "all three expected identities are required",
            ));
        }
    }
    let response = request(Method::AgentGet(AgentTarget {
        target: args[0].clone(),
    }))?;
    let agent = &response["result"]["agent"];
    if agent["agent"] != "opencode"
        || !matches!(agent["agent_status"].as_str(), Some("idle" | "done"))
        || agent["launch_pending"] == true
        || agent["agent_session"]["source"] != "herdr:opencode"
        || agent["agent_session"]["kind"] != "id"
    {
        return Err(io::Error::other(
            "control requires an idle identified OpenCode root; other agents are not supported",
        ));
    }
    let pane = agent["pane_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing pane"))?;
    let terminal = agent["terminal_id"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing terminal"))?;
    let session = agent["agent_session"]["value"]
        .as_str()
        .ok_or_else(|| io::Error::other("missing session"))?;
    let name = agent["name"]
        .as_str()
        .ok_or_else(|| io::Error::other("unnamed instance; use managed agent start first"))?;
    if exit && (expected_session != Some(session) || expected_terminal != Some(terminal)) {
        return Err(io::Error::other(
            "expected session or terminal changed; no exit requested",
        ));
    }
    let process = request(Method::PaneProcessInfo(PaneProcessInfoParams {
        pane_id: Some(pane.into()),
    }))?;
    let process = &process["result"]["process_info"];
    if process["terminal_id"] != terminal {
        return Err(io::Error::other("terminal identity unavailable or changed"));
    }
    let shell = process["shell_pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok())
        .ok_or_else(|| io::Error::other("missing shell process"))?;
    let context = control(agent, "inspect")?;
    if !process["foreground_processes"]
        .as_array()
        .is_some_and(|processes| processes.iter().any(|p| p["pid"] == context["pid"]))
    {
        return Err(io::Error::other(
            "agent is not the verified foreground process",
        ));
    }
    let launch_args: Vec<String> =
        serde_json::from_value(context["args"].clone()).map_err(io::Error::other)?;
    if launch_args
        .iter()
        .any(|arg| arg.chars().any(char::is_control))
    {
        return Err(io::Error::other("unsafe resume arguments"));
    }
    #[cfg(windows)]
    if launch_args.iter().any(|arg| arg.contains(['%', '!'])) {
        return Err(io::Error::other(
            "Windows resume arguments contain unsupported shell expansion characters",
        ));
    }
    if exit {
        if context["pid"].as_u64() != expected_pid.map(u64::from) {
            return Err(io::Error::other(
                "expected process changed; no exit requested",
            ));
        }
        // The integration rechecks its actual UI and server state immediately before normal exit.
        // This is an acknowledgement only: no process waiting, relaunch, or prompt submission here.
        if control(agent, "exit")? != context {
            return Err(io::Error::other(
                "exit context changed after acknowledgement; inspect before any next action",
            ));
        }
    }
    println!(
        "{}",
        json!({"type":if exit {"agent_exit_requested"} else {"agent_resume_context"},
        "agent":"opencode", "name":name, "pane_id":pane, "terminal_id":terminal,
        "pid":context["pid"], "shell_pid":shell, "session":session, "cwd":context["cwd"], "args":launch_args})
    );
    Ok(0)
}
