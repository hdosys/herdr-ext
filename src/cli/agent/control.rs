//! Bounded per-agent control. Selection, restart sequencing and presentation belong to callers.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::{json, Value};

use crate::api::schema::{AgentTarget, Method, PaneProcessInfoParams, Request};

fn refusal(code: &str, message: impl std::fmt::Display) -> Value {
    json!({"error":{"code":code,"message":message.to_string()}})
}

fn failure(error: impl std::fmt::Display) -> Value {
    refusal("command_failed", error)
}

fn request(method: Method) -> Result<Value, Value> {
    let client = super::super::target::api_client().map_err(failure)?;
    let status = client
        .status_with_timeout(Duration::from_secs(2))
        .map_err(failure)?;
    if status.protocol != Some(crate::protocol::PROTOCOL_VERSION) {
        return Err(refusal(
            "agent_control_unavailable",
            "Herdr server protocol does not match",
        ));
    }
    let response = client
        .request_value_with_timeout(
            &Request {
                id: "cli:agent:control".into(),
                method,
            },
            Duration::from_secs(3),
        )
        .map_err(failure)?;
    if response.get("error").is_some() {
        return Err(response);
    }
    Ok(response)
}

fn control(agent: &Value, action: &str) -> Result<Value, Value> {
    let marker = agent["tokens"]["opencode_control"]
        .as_str()
        .ok_or_else(|| {
            refusal(
                "agent_control_unavailable",
                "agent control integration unavailable",
            )
        })?;
    let parts: Vec<_> = marker.split(':').collect();
    let port = parts
        .get(1)
        .and_then(|part| part.parse::<u16>().ok())
        .filter(|port| *port != 0)
        .ok_or_else(|| {
            refusal(
                "agent_control_unavailable",
                "invalid agent control endpoint",
            )
        })?;
    if parts.len() != 3 {
        return Err(refusal(
            "agent_control_unavailable",
            "invalid agent control endpoint",
        ));
    }
    let mut stream = TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        Duration::from_secs(2),
    )
    .map_err(failure)?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(failure)?;
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .map_err(failure)?;
    writeln!(
        stream,
        "{}",
        json!({"action":action, "token":parts[2],
        "pane":agent["pane_id"], "session":agent["agent_session"]["value"]})
    )
    .map_err(failure)?;
    let mut line = String::new();
    BufReader::new(stream.take(65536))
        .read_line(&mut line)
        .map_err(failure)?;
    let reply: Value = serde_json::from_str(&line).map_err(failure)?;
    if reply["ok"] != true {
        return Err(refusal(
            "agent_control_blocked",
            reply["reason"].as_str().unwrap_or("agent control refused"),
        ));
    }
    if reply["pid"].as_u64().map(|pid| pid.to_string()).as_deref() != Some(parts[0])
        || reply["session"] != agent["agent_session"]["value"]
    {
        return Err(refusal(
            "agent_identity_changed",
            "agent control identity changed",
        ));
    }
    Ok(reply)
}

pub(super) fn run(args: &[String], exit: bool) -> io::Result<i32> {
    let response = match execute(args, exit) {
        Ok(response) | Err(response) => response,
    };
    super::super::print_response(&response)
}

fn execute(args: &[String], exit: bool) -> Result<Value, Value> {
    if super::super::target::is_remote() {
        return Err(refusal(
            "agent_control_unavailable",
            "agent context and exit controls support local Herdr sessions only",
        ));
    }
    if args.len() != if exit { 7 } else { 1 } {
        return Err(refusal(
            "invalid_request",
            if exit {
                "usage: herdr agent request-exit TARGET --expect-pid PID --expect-session SID --expect-terminal TERMINAL"
            } else {
                "usage: herdr agent resume-context TARGET"
            },
        ));
    }
    let (mut expected_pid, mut expected_session, mut expected_terminal) = (None, None, None);
    if exit {
        for pair in args[1..].chunks_exact(2) {
            match pair[0].as_str() {
                "--expect-pid" if expected_pid.is_none() => {
                    expected_pid = pair[1].parse::<u32>().ok().filter(|pid| *pid != 0);
                    if expected_pid.is_none() {
                        return Err(refusal(
                            "invalid_request",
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
                _ => {
                    return Err(refusal(
                        "invalid_request",
                        "unknown or duplicate expected identity",
                    ))
                }
            }
        }
        if expected_pid.is_none() || expected_session.is_none() || expected_terminal.is_none() {
            return Err(refusal(
                "invalid_request",
                "all three expected identities are required",
            ));
        }
    }
    let response = request(Method::AgentGet(AgentTarget {
        target: args[0].clone(),
    }))?;
    let agent = &response["result"]["agent"];
    if agent["agent"] != "opencode" {
        return Err(refusal(
            "agent_control_unavailable",
            "control currently supports OpenCode only",
        ));
    }
    if !matches!(agent["agent_status"].as_str(), Some("idle" | "done"))
        || agent["launch_pending"] == true
    {
        let code = if matches!(agent["agent_status"].as_str(), Some("working" | "busy"))
            || agent["launch_pending"] == true
        {
            "agent_not_idle"
        } else {
            "agent_control_blocked"
        };
        return Err(refusal(
            code,
            "control requires an idle agent without a pending launch",
        ));
    }
    if agent["agent_session"]["source"] != "herdr:opencode"
        || agent["agent_session"]["kind"] != "id"
    {
        return Err(refusal(
            "agent_control_blocked",
            "control requires an identified OpenCode root",
        ));
    }
    let pane = agent["pane_id"]
        .as_str()
        .ok_or_else(|| refusal("agent_control_blocked", "missing pane"))?;
    let terminal = agent["terminal_id"]
        .as_str()
        .ok_or_else(|| refusal("agent_control_blocked", "missing terminal"))?;
    let session = agent["agent_session"]["value"]
        .as_str()
        .ok_or_else(|| refusal("agent_control_blocked", "missing session"))?;
    let name = agent["name"].as_str().ok_or_else(|| {
        refusal(
            "agent_control_blocked",
            "unnamed instance; use managed agent start first",
        )
    })?;
    if exit && (expected_session != Some(session) || expected_terminal != Some(terminal)) {
        return Err(refusal(
            "agent_identity_changed",
            "expected session or terminal changed; no exit requested",
        ));
    }
    let process = request(Method::PaneProcessInfo(PaneProcessInfoParams {
        pane_id: Some(pane.into()),
    }))?;
    let process = &process["result"]["process_info"];
    if process["terminal_id"] != terminal {
        return Err(refusal(
            "agent_identity_changed",
            "terminal identity unavailable or changed",
        ));
    }
    let shell = process["shell_pid"]
        .as_u64()
        .and_then(|pid| u32::try_from(pid).ok())
        .ok_or_else(|| refusal("agent_control_blocked", "missing shell process"))?;
    let context = control(agent, "inspect")?;
    if !process["foreground_processes"]
        .as_array()
        .is_some_and(|processes| processes.iter().any(|p| p["pid"] == context["pid"]))
    {
        return Err(refusal(
            "agent_identity_changed",
            "agent is not the verified foreground process",
        ));
    }
    let launch_args: Vec<String> =
        serde_json::from_value(context["args"].clone()).map_err(failure)?;
    if launch_args
        .iter()
        .any(|arg| arg.chars().any(char::is_control))
    {
        return Err(refusal("agent_control_blocked", "unsafe resume arguments"));
    }
    #[cfg(windows)]
    if launch_args.iter().any(|arg| arg.contains(['%', '!'])) {
        return Err(refusal(
            "agent_control_blocked",
            "Windows resume arguments contain unsupported shell expansion characters",
        ));
    }
    if exit {
        if context["pid"].as_u64() != expected_pid.map(u64::from) {
            return Err(refusal(
                "agent_identity_changed",
                "expected process changed; no exit requested",
            ));
        }
        // The integration rechecks its actual UI and server state immediately before normal exit.
        // This is an acknowledgement only: no process waiting, relaunch, or prompt submission here.
        if control(agent, "exit")? != context {
            return Err(refusal(
                "command_failed",
                "exit context changed after acknowledgement; inspect before any next action",
            ));
        }
    }
    Ok(
        json!({"type":if exit {"agent_exit_requested"} else {"agent_resume_context"},
        "agent":"opencode", "name":name, "pane_id":pane, "terminal_id":terminal,
        "pid":context["pid"], "shell_pid":shell, "session":session, "cwd":context["cwd"], "args":launch_args}),
    )
}
