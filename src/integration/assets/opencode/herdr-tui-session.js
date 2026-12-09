// installed by herdr
// managed by herdr; reinstalling or updating the integration overwrites this file.
// HERDR_INTEGRATION_ID=opencode-tui
// HERDR_INTEGRATION_VERSION=31

import net from "node:net";
import { randomUUID } from "node:crypto";
import path from "node:path";

const SOURCE = "herdr:opencode";
const AGENT = "opencode";
const ROUTE_POLL_INTERVAL_MS = 100;
const SELECTION_RETRY_DELAYS_MS = [100, 400, 1_000];
const SUBAGENT_SESSION_ENV = "HERDR_OPENCODE_SUBAGENT_SESSION_ID";
const MAX_RESPONSE_CHARACTERS = 64 * 1024;

// Reuse the current invocation, but never replay consumed startup actions.
// Unknown CLI grammar is refused instead of guessing at option/value boundaries.
export function resumeArguments(args, cwd, sessionID) {
  const values = new Set(["--model", "-m", "--agent", "--port", "--hostname",
    "--mdns-domain", "--cors", "--log-level"]);
  const flags = new Set(["--auto", "--yolo", "--dangerously-skip-permissions",
    "--print-logs", "--mdns", "--no-mdns"]);
  const result = [cwd];
  let project = false;
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    const key = arg.split("=", 1)[0];
    if (["--session", "-s", "--prompt"].includes(key)) {
      if (!arg.includes("=") && typeof args[++i] !== "string") throw new Error("missing option value");
    } else if (["--continue", "-c", "--fork"].includes(arg)) {
      // Session selection is replaced below; a startup prompt is not a continuation.
    } else if (values.has(key)) {
      result.push(arg);
      if (!arg.includes("=")) {
        if (typeof args[i + 1] !== "string") throw new Error("missing option value");
        result.push(args[++i]);
      }
    } else if (flags.has(arg)) {
      result.push(arg);
    } else if (!arg.startsWith("-") && !project) {
      if (["attach", "run", "serve", "web", "acp"].includes(arg)) throw new Error("only a local root TUI can restart");
      project = true;
    } else {
      throw new Error("unsupported launch option; no resume context available");
    }
  }
  return [...result, "--session", sessionID];
}

async function resumeContext(api, sessionID) {
  const input = api.renderer?.currentFocusedRenderable;
  if (!api.state.ready || api.route.current?.name !== "session" ||
      api.route.current.params?.sessionID !== sessionID ||
      !api.state.session.get(sessionID) || api.state.session.get(sessionID).parentID ||
      process.env[SUBAGENT_SESSION_ENV] || api.ui?.dialog.open ||
      !input?.focused || input.isDestroyed || input.traits?.role !== "prompt" ||
      input.traits?.owner !== "opencode" || typeof input.plainText !== "string" || input.plainText.length) {
    throw new Error("session, dialog, or nonempty prompt does not allow controlled exit");
  }
  if (!api.keymap?.dispatchCommand || !/^opencode(?:\.exe)?$/i.test(path.basename(process.execPath))) {
    throw new Error("control requires the native OpenCode TUI with keymap support");
  }
  const signal = AbortSignal.timeout(2000);
  const options = { signal, throwOnError: true };
  const [status, permission, question] = await Promise.all([
    api.client.session.status({}, options), api.client.permission.list({}, options),
    api.client.question.list({}, options),
  ]);
  if (!status.data || !Array.isArray(permission.data) || !Array.isArray(question.data)) {
    throw new Error("activity inspection unavailable");
  }
  if (Object.values(status.data).some((state) => state.type !== "idle") ||
      permission.data.length || question.data.length || api.ui.dialog.open ||
      api.route.current?.params?.sessionID !== sessionID || input.plainText.length ||
      ["busy", "retry"].includes(api.state.session.status(sessionID)?.type)) {
    throw new Error("active work or approval/question; skipped without queuing");
  }
  const cwd = process.cwd();
  return { pid: process.pid, session: sessionID, cwd,
    args: resumeArguments(process.argv.slice(2), cwd, sessionID) };
}

// One process-local control endpoint, no durable requests or delayed restarts.
// Loopback plus an unguessable capability avoids exposing exit to web origins.
async function serveControl(api, report, signal) {
  if (process.env[SUBAGENT_SESSION_ENV] || !api.keymap?.dispatchCommand) return;
  const token = randomUUID();
  const sockets = new Set();
  let exiting = false;
  const server = net.createServer((socket) => {
    sockets.add(socket);
    socket.setEncoding("utf8");
    const deadline = setTimeout(() => socket.destroy(), 3000);
    socket.on("error", () => socket.destroy());
    socket.on("close", () => { clearTimeout(deadline); sockets.delete(socket); });
    let data = "";
    let handled = false;
    socket.on("data", async (chunk) => {
      if (handled) return;
      data += chunk;
      if (data.length > 4096) return socket.destroy();
      if (!data.includes("\n")) return;
      handled = true;
      try {
        const request = JSON.parse(data.slice(0, data.indexOf("\n")));
        if (request.token !== token || request.pane !== process.env.HERDR_PANE_ID ||
            !["inspect", "exit"].includes(request.action) || exiting || signal.aborted) {
          throw new Error("stale or invalid control request");
        }
        const snapshot = await resumeContext(api, request.session);
        if (signal.aborted || socket.destroyed || exiting) throw new Error("control request expired");
        if (request.action === "exit") exiting = true;
        socket.end(`${JSON.stringify({ ok: true, ...snapshot })}\n`, () => {
          // Normal OpenCode exit. Its non-atomic idle/exit race is documented.
          // No signals, process kills, or prompt submission are used here.
          if (request.action === "exit") api.keymap.dispatchCommand("app.exit");
        });
      } catch (error) {
        socket.end(`${JSON.stringify({ ok: false, reason: error.message })}\n`);
      }
    });
  });
  server.on("error", () => {}); // Missing endpoint remains an explicit CLI refusal.
  api.lifecycle.onDispose(() => {
    server.close();
    for (const socket of sockets) socket.destroy();
  });
  await new Promise((resolve) => {
    server.once("error", resolve);
    server.listen(0, "127.0.0.1", resolve);
  });
  const address = server.address();
  if (address && !signal.aborted) {
    await report("pane.report_metadata", {
      pane_id: process.env.HERDR_PANE_ID, source: SOURCE, agent: AGENT,
      applies_to_source: SOURCE,
      tokens: { opencode_control: `${process.pid}:${address.port}:${token}` },
    }, signal);
  }
}

function requestOnce(method, params, signal) {
  const socketPath = process.env.HERDR_SOCKET_PATH;
  if (!socketPath || signal.aborted) {
    return Promise.resolve();
  }

  const socketEndpoint =
    process.platform === "win32" ? `\\\\.\\pipe\\${socketPath}` : socketPath;
  const request = {
    id: `${SOURCE}:tui:${Date.now()}:${Math.floor(Math.random() * 1_000_000)
      .toString()
      .padStart(6, "0")}`,
    method,
    params,
  };

  return new Promise((resolve) => {
    let client;
    let buffer = "";
    let finished = false;
    const finish = (response) => {
      if (finished) return;
      finished = true;
      clearTimeout(timeout);
      signal.removeEventListener("abort", abort);
      client?.destroy();
      resolve(response);
    };
    const abort = () => finish();
    const timeout = setTimeout(abort, 500);
    signal.addEventListener("abort", abort, { once: true });
    client = net.createConnection(socketEndpoint, () => {
      if (signal.aborted) return abort();
      client.write(`${JSON.stringify(request)}\n`);
    });
    client.on("data", (chunk) => {
      buffer += chunk.toString();
      if (buffer.length > MAX_RESPONSE_CHARACTERS) return abort();
      let newline;
      while ((newline = buffer.indexOf("\n")) >= 0) {
        const line = buffer.slice(0, newline);
        buffer = buffer.slice(newline + 1);
        try {
          const response = JSON.parse(line);
          if (response?.id === request.id) return finish(response);
        } catch {
          // Only a complete, correlated response acknowledges this request.
        }
      }
    });
    client.on("error", abort);
    client.on("end", abort);
    client.on("close", abort);
  });
}

export default {
  id: "herdr.opencode.session-selection",
  tui: async (api) => {
    if (
      process.env.HERDR_ENV !== "1" ||
      !process.env.HERDR_SOCKET_PATH ||
      !process.env.HERDR_PANE_ID
    ) {
      return;
    }

    let selectedSessionID;
    let confirmedSessionID;
    let reportedChildState;
    let reportedTitle = "";
    let reportSeq = Date.now() * 1000;
    let retryIndex = 0;
    let nextReportAt = 0;
    let reportPending = false;
    let readinessReported = false;
    let controlStarted = false;
    const controller = new AbortController();
    const reportPromptReady = async () => {
      const input = api.renderer?.currentFocusedRenderable;
      if (readinessReported || reportPending || process.env[SUBAGENT_SESSION_ENV] ||
          !api.state.ready || api.ui?.dialog.open || !input?.focused || input.isDestroyed ||
          input.traits?.owner !== "opencode" || input.traits?.role !== "prompt") return;
      reportPending = true;
      try {
        const target = process.env.HERDR_PANE_ID;
        const observed = await requestOnce("agent.get", { target }, controller.signal);
        const agent = observed?.result?.agent;
        if (agent?.pane_id !== target || agent.agent !== AGENT) return;
        if (!agent.launch_pending) {
          readinessReported = true;
          return;
        }
        // A process/idle fallback does not prove an input widget exists. This
        // separate source admits startup without changing lifecycle/session state.
        const response = await requestOnce("pane.report_agent", {
          pane_id: target, source: "herdr:opencode:ready", agent: AGENT,
          state: "idle", suppress_completion: true, seq: ++reportSeq,
        }, controller.signal);
        if (response?.result?.type === "ok") {
          const confirmed = await requestOnce("agent.get", { target }, controller.signal);
          readinessReported = confirmed?.result?.agent?.pane_id === target &&
            confirmed.result.agent.interactive_ready === true;
        }
      } finally {
        reportPending = false;
      }
    };
    const syncSelectedSession = async () => {
      if (controller.signal.aborted) return;
      const route = api.route.current;
      const sessionID = route?.name === "session" ? route.params?.sessionID : undefined;
      const session =
        typeof sessionID === "string" && sessionID
          ? api.state.session.get(sessionID)
          : undefined;
      const subagentSessionID = process.env[SUBAGENT_SESSION_ENV];
      const ownsSession = subagentSessionID
        ? sessionID === subagentSessionID
        : !session?.parentID;
      if (route?.name === "home") await reportPromptReady();
      if (!session || !ownsSession) {
        selectedSessionID = undefined;
        confirmedSessionID = undefined;
        reportedChildState = undefined;
        retryIndex = 0;
        nextReportAt = 0;
        return;
      }
      if (sessionID !== selectedSessionID) {
        selectedSessionID = sessionID;
        confirmedSessionID = undefined;
        reportedChildState = undefined;
        retryIndex = 0;
        nextReportAt = 0;
      }
      if (reportPending) return;
      const title = typeof session.title === "string" ? session.title.trim() : "";
      if (confirmedSessionID === sessionID && title !== reportedTitle) {
        confirmedSessionID = undefined;
        retryIndex = 0;
        nextReportAt = 0;
      }
      if (confirmedSessionID === sessionID) {
        if (!subagentSessionID) {
          if (!controlStarted) {
            controlStarted = true;
            await serveControl(api, requestOnce, controller.signal);
          }
          await reportPromptReady();
          return;
        }
        if (!api.state.ready) return;
        // Attach loads the TUI plugin, not a server lifecycle plugin. Reuse its
        // synchronized snapshot after selection is accepted, including activity
        // that began before this pane attached. The existing route check owns it.
        const status = api.state.session.status(sessionID)?.type;
        const blocked = api.state.session.permission(sessionID).length > 0 ||
          api.state.session.question(sessionID).length > 0;
        const state = blocked ? "blocked" : status === "busy" || status === "retry"
          ? "working" : status === "idle" || status === undefined ? "idle" : "unknown";
        if (state === reportedChildState) return;
        reportedChildState = state;
        reportPending = true;
        try {
          await requestOnce("pane.report_agent", {
            pane_id: process.env.HERDR_PANE_ID,
            source: SOURCE,
            agent: AGENT,
            agent_session_id: sessionID,
            state,
            seq: ++reportSeq,
          }, controller.signal);
        } finally {
          reportPending = false;
        }
        return;
      }
      if (Date.now() < nextReportAt) {
        return;
      }

      const reportingSessionID = sessionID;
      reportPending = true;
      let confirmed = false;
      try {
        const paneID = process.env.HERDR_PANE_ID;
        const response = await requestOnce("pane.report_agent_session", {
          pane_id: paneID,
          source: SOURCE,
          agent: AGENT,
          agent_session_id: reportingSessionID,
          session_start_source: "select",
        }, controller.signal);
        if (response?.result?.type === "ok") {
          // A report can be received but rejected or pending process detection.
          // Read back the existing authority instead of counting delivery attempts.
          const observed = await requestOnce("pane.get", { pane_id: paneID }, controller.signal);
          const pane = observed?.result?.type === "pane_info" ? observed.result.pane : undefined;
          const session = pane?.agent_session;
          confirmed = pane?.pane_id === paneID && session?.source === SOURCE &&
            session?.agent === AGENT && session?.kind === "id" &&
            session?.value === reportingSessionID;
        }
        if (confirmed && title !== reportedTitle &&
            api.route.current?.params?.sessionID === reportingSessionID) {
          // Only this pane's selected TUI publishes its synchronized title.
          // Reuse selection acknowledgement and bounded retries, not a new poller.
          const metadata = await requestOnce("pane.report_metadata", {
            pane_id: paneID, source: "herdr:opencode:title",
            agent: AGENT, applies_to_source: SOURCE,
            ...(title ? { title } : { clear_title: true }), seq: ++reportSeq,
          }, controller.signal);
          confirmed = metadata?.result?.type === "ok";
          if (confirmed) reportedTitle = title;
        }
      } catch {
        // Best-effort reporting retries below while the selected route remains active.
      } finally {
        reportPending = false;
      }
      if (controller.signal.aborted) return;
      if (selectedSessionID !== reportingSessionID ||
          api.route.current?.params?.sessionID !== reportingSessionID) {
        retryIndex = 0;
        nextReportAt = 0;
        return;
      }
      if (confirmed) {
        confirmedSessionID = reportingSessionID;
        retryIndex = 0;
        nextReportAt = Number.POSITIVE_INFINITY;
        await syncSelectedSession();
        return;
      }
      const retryDelay = SELECTION_RETRY_DELAYS_MS[retryIndex];
      retryIndex += 1;
      nextReportAt = retryDelay === undefined ? Number.POSITIVE_INFINITY : Date.now() + retryDelay;
    };

    const stopStatus = api.event.on("session.status", (event) => {
      if (event.properties.sessionID === selectedSessionID &&
          retryIndex > SELECTION_RETRY_DELAYS_MS.length) {
        retryIndex = 0;
        nextReportAt = 0;
        void syncSelectedSession();
      }
    });
    const stopConnected = api.event.on("server.connected", () => {
      confirmedSessionID = undefined;
      reportedChildState = undefined;
      reportedTitle = undefined;
      retryIndex = 0;
      nextReportAt = 0;
      void syncSelectedSession();
    });
    const routePoll = setInterval(() => void syncSelectedSession(), ROUTE_POLL_INTERVAL_MS);
    api.lifecycle.onDispose(() => {
      controller.abort();
      clearInterval(routePoll);
      stopStatus();
      stopConnected();
    });
    await syncSelectedSession();
  },
};
