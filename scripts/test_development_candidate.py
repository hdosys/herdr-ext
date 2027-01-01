from __future__ import annotations

import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts.development_candidate import check_client, check_source
from scripts.test_delta_workflow import run_git


class DevelopmentCandidateTests(unittest.TestCase):
    def test_only_the_requested_clean_source_passes(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            source = Path(directory)
            run_git(source, ["init"])
            manifest = source / "Cargo.toml"
            manifest.write_bytes(b"[package]\n")
            run_git(source, ["add", "Cargo.toml"])
            commit = ["-c", "user.name=Test", "-c", "user.email=test@example.com", "commit"]
            run_git(source, [*commit, "-m", "source"])
            sha = run_git(source, ["rev-parse", "HEAD"])
            self.assertEqual(check_source(source, sha), run_git(source, ["write-tree"]))
            run_git(source, [*commit, "--allow-empty", "-m", "advanced"])
            with self.assertRaisesRegex(ValueError, "expected development commit"):
                check_source(source, sha)
            manifest.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "tracked development source changed"):
                check_source(source, run_git(source, ["rev-parse", "HEAD"]))

    def test_matching_version_does_not_excuse_incompatible_client_status(self) -> None:
        identity = {
            "build_freshness": "2026.11.06.0928Z",
            "build_id": "0123456789ab.abcdef123456",
            "base_version": "0.9.5",
            "protocol": 22,
            "endpoint_generation": 1,
        }
        version = "herdr-ext 2026.11.06.0928Z (local, Herdr 0.9.5, build 0123456789ab.abcdef123456)"
        status = {
            "version": "2026.11.06.0928Z+0123456789ab.abcdef123456",
            "build_id": identity["build_id"],
            "herdr_version": "0.9.5",
            "protocol": 22,
            "endpoint_protocol_generation": 2,
        }
        with patch("subprocess.check_output", side_effect=[version, json.dumps(status)]):
            with self.assertRaisesRegex(ValueError, "endpoint_protocol_generation mismatch"):
                check_client(Path("herdr"), identity)
