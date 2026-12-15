"""Compile isolated source copies. Require runtime proof that a failed mutant executed."""

import json
import os
import shutil
import subprocess
import time
from pathlib import Path

SELECTOR = """
macro_rules! mutant {
    ($id:literal, $original:expr, $replacement:expr) => {
        if enabled($id) { $replacement } else { $original }
    }
}

fn enabled(id: u8) -> bool {
    static ID: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    static SEEN: std::sync::Once = std::sync::Once::new();
    let selected = ID.get_or_init(|| std::env::var("GAEB_MUTANT").ok()
        .and_then(|s| s.parse().ok()).unwrap_or_default());
    if id != *selected { return false; }
    SEEN.call_once(|| eprintln!("GAEB-MUTANT-{id}: active"));
    true
}
"""


def cargo(project, args, target):
    proc = subprocess.run(
        ["cargo", *args, "--locked", "--message-format=json-render-diagnostics"],
        cwd=project,
        check=True,
        stdout=subprocess.PIPE,
        text=True,
    )
    for line in proc.stdout.splitlines():
        obj = json.loads(line)
        if (
            obj.get("target", {}).get("name") == target
            and obj["reason"] == "compiler-artifact"
        ):
            return Path(obj["executable"] or obj["filenames"][0])
    raise RuntimeError(target)


def build(repo, work, instrument, target="corpus"):
    project = work / "project"
    project.mkdir()
    for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        shutil.copyfile(repo / name, project / name)
    for name in ("crates", "bindings"):
        shutil.copytree(
            repo / name,
            project / name,
            ignore=shutil.ignore_patterns(
                "target", "*.so", "*.pyd", "__pycache__", ".venv"
            ),
        )
    (project / "verification").mkdir()
    shutil.copyfile(
        repo / "verification/rounding.tsv", project / "verification/rounding.tsv"
    )
    core = project / "crates/bimrails-gaeb"
    instrument(core)
    extension = cargo(project, ["build", "--workspace"], "_core")
    binary = cargo(
        project,
        ["test", "-p", "bimrails-gaeb", "--test", target, "--no-run"],
        target,
    )
    package = project / "bindings/python/python"
    shutil.copyfile(
        extension,
        package
        / "bimrails_gaeb"
        / ("_core.pyd" if os.name == "nt" else "_core.abi3.so"),
    )
    return binary, package


def exercise(work, command, name, index):
    start = time.monotonic()
    proc = subprocess.run(
        command,
        cwd=work,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        env=dict(os.environ, GAEB_MUTANT=str(index)),
        timeout=240,
        check=False,
    )
    elapsed = round(time.monotonic() - start, 3)
    (work / f"{index:02}-{name}.log").write_bytes(proc.stdout)
    reached = f"GAEB-MUTANT-{index}: active".encode() in proc.stdout
    if proc.returncode:
        if not index or not reached or proc.returncode < 0:
            raise RuntimeError(f"unattributed failure in {index:02}-{name}.log")
        status = "detected"
    else:
        status = "survived" if index else "baseline"
    return {"status": status, "reached": reached, "seconds": elapsed}
