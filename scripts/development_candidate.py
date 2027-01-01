"""Pin a published development tree and verify its native Actions payloads."""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import zipfile
from datetime import datetime, timezone
from pathlib import Path

from .delta_workflow import DEVELOPMENT_BRANCH, PROJECT_ROOT, _run_git, latest_build_zig
from .package_windows_conpty import pe_machine, sha256_file
from .preview import candidate_build_id, read_endpoint_protocol_generation


def check_source(source: Path, expected: str) -> str:
    head = _run_git(source, ["rev-parse", "HEAD"]).stdout.strip()
    if not re.fullmatch(r"[0-9a-f]{40}", expected) or head != expected:
        raise ValueError(f"expected development commit {expected!r}, checked out {head}")
    if _run_git(source, ["status", "--porcelain", "--untracked-files=no"]).stdout:
        raise ValueError("tracked development source changed")
    return _run_git(source, ["rev-parse", "HEAD^{tree}"]).stdout.strip()


def select(source: Path) -> dict[str, object]:
    import tomllib

    sha = os.environ["EXPECTED_SOURCE"]
    tree = check_source(source, sha)
    base = (PROJECT_ROOT / "patches/delta/BASE").read_text(encoding="ascii").strip()
    control = os.environ["GITHUB_SHA"]
    run = os.environ["GITHUB_RUN_ID"]
    attempt = int(os.environ["GITHUB_RUN_ATTEMPT"])
    build_id = candidate_build_id(base, control, run, attempt)
    _run_git(source, ["merge-base", "--is-ancestor", base, sha])
    package = tomllib.loads((source / "Cargo.toml").read_text(encoding="utf-8"))["package"]
    rust = tomllib.loads((source / "rust-toolchain.toml").read_text(encoding="utf-8"))
    channel = rust["toolchain"]["channel"]
    if package["name"] != "herdr" or not all(
        re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", value) for value in (package["version"], channel)
    ):
        raise ValueError("expected exact Herdr and Rust versions")
    wire = (source / "src/protocol/wire.rs").read_text(encoding="utf-8")
    protocol = re.search(r"pub const PROTOCOL_VERSION: u32 = ([0-9]+);", wire)
    if not protocol:
        raise ValueError("could not read development wire protocol")
    return {
        "schema_version": 1,
        "repository": os.environ["GITHUB_REPOSITORY"],
        "workflow": ".github/workflows/development.yml",
        "workflow_run_id": int(run),
        "workflow_run_attempt": attempt,
        "workflow_sha": control,
        "source_branch": DEVELOPMENT_BRANCH,
        "source_sha": sha,
        "source_tree": tree,
        "upstream_sha": base,
        "base_version": package["version"],
        "build_id": build_id,
        "build_freshness": datetime.now(timezone.utc).strftime("%Y.%m.%d.%H%MZ"),
        "protocol": int(protocol[1]),
        "endpoint_generation": read_endpoint_protocol_generation(source / "src/protocol/endpoint.rs"),
        "rust_version": channel,
        "zig_version": latest_build_zig(source),
    }


def check_client(executable: Path, identity: dict[str, object]) -> str:
    def query(*args: str) -> str:
        return subprocess.check_output([executable, *args], text=True, timeout=30).strip()

    freshness = identity["build_freshness"]
    build = identity["build_id"]
    base = identity["base_version"]
    version = f"herdr-ext {freshness} (local, Herdr {base}, build {build})"
    if query("--version") != version:
        raise ValueError(f"development client does not report {version}")
    status = json.loads(query("status", "client", "--json"))
    expected = {
        "version": f"{freshness}+{build}",
        "build_id": build,
        "herdr_version": base,
        "protocol": identity["protocol"],
        "endpoint_protocol_generation": identity["endpoint_generation"],
    }
    for key, value in expected.items():
        if status[key] != value or type(status[key]) is not type(value):
            raise ValueError(f"development client {key} mismatch: expected {value!r}")
    return version


def record(source: Path, artifact: Path) -> None:
    identity = json.loads(os.environ["IDENTITY"])
    if check_source(source, identity["source_sha"]) != identity["source_tree"]:
        raise ValueError("development tree differs from the selected tree")
    platform = os.environ["PLATFORM"]
    target = os.environ["TARGET"]
    if platform == "windows-x86_64":
        payload = artifact / "herdr.zip"
        executable = source / "target" / target / "release/herdr.exe"
        with zipfile.ZipFile(payload) as archive:
            runtime = archive.read("herdr.exe")
            if pe_machine(runtime) != 0x8664 or runtime != executable.read_bytes():
                raise ValueError("portable ZIP does not contain the built x64 client")
    else:
        executable = payload = artifact / "herdr"
    version = check_client(executable, identity)
    digest = sha256_file(payload)
    metadata = {
        **identity,
        "platform": platform,
        "target": target,
        "cli_version": version,
        "filename": payload.name,
        "sha256": digest,
        "executable_sha256": digest if payload == executable else sha256_file(executable),
    }
    text = json.dumps(metadata, indent=2) + "\n"
    (artifact / "DEVELOPMENT_CANDIDATE.json").write_bytes(text.encode("utf-8"))
    print(text)


if __name__ == "__main__":
    source = PROJECT_ROOT.parent / "source"
    if sys.argv[1:] == ["select"]:
        identity = select(source)
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            print(f"identity={json.dumps(identity)}", file=output)
    elif sys.argv[1:] == ["record"]:
        record(source, PROJECT_ROOT.parent / "artifact")
    else:
        raise SystemExit("expected select or record")
