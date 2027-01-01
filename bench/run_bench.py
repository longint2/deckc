#!/usr/bin/env python3
"""Reproducible CLI benchmark suite for deckc (Python stdlib only).

Usage:
    cargo build --release
    python3 bench/run_bench.py
    python3 bench/run_bench.py --runs 25 --json
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def detect_cpu() -> str:
    sys_name = platform.system()
    if sys_name == "Darwin":
        try:
            out = subprocess.check_output(
                ["sysctl", "-n", "machdep.cpu.brand_string"],
                text=True,
                stderr=subprocess.DEVNULL,
            ).strip()
            if out:
                return out
        except Exception:
            pass
    elif sys_name == "Linux":
        try:
            for line in Path("/proc/cpuinfo").read_text(errors="ignore").splitlines():
                if line.lower().startswith("model name"):
                    return line.split(":", 1)[1].strip()
        except Exception:
            pass
    return platform.processor() or platform.machine()


def resolve_binary(repo_root: Path, explicit: str | None) -> Path:
    if explicit:
        p = Path(explicit).expanduser().resolve()
        if not p.is_file():
            sys.exit(f"Binary not found: {p}")
        return p
    local = repo_root / "target" / "release" / ("deckc.exe" if os.name == "nt" else "deckc")
    if local.is_file():
        return local
    found = shutil.which("deckc")
    if found:
        return Path(found).resolve()
    sys.exit("Could not find deckc binary. Run `cargo build --release` or pass --bin PATH.")


def time_cmd(cmd: list[str], cwd: Path, runs: int, allowed_codes: tuple[int, ...] = (0,)) -> dict:
    samples_ms: list[float] = []
    # 1 warmup run to match typical steady-state OS page cache
    warmup = subprocess.run(cmd, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if warmup.returncode not in allowed_codes:
        raise RuntimeError(f"Command failed (exit {warmup.returncode}): {' '.join(cmd)}")

    for _ in range(runs):
        t0 = time.perf_counter()
        proc = subprocess.run(cmd, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
        if proc.returncode not in allowed_codes:
            raise RuntimeError(f"Command failed (exit {proc.returncode}): {' '.join(cmd)}")
        samples_ms.append(elapsed_ms)

    samples_ms.sort()
    p95_idx = min(len(samples_ms) - 1, max(0, int(round(0.95 * (len(samples_ms) - 1)))))
    return {
        "runs": runs,
        "median_ms": round(statistics.median(samples_ms), 2),
        "p95_ms": round(samples_ms[p95_idx], 2),
        "min_ms": round(samples_ms[0], 2),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Reproducible benchmark for deckc.")
    parser.add_argument("--bin", dest="binary", help="Path to deckc binary")
    parser.add_argument("--runs", type=int, default=15, help="Iterations per CLI operation (default: 15)")
    parser.add_argument(
        "--preview-runs",
        type=int,
        default=5,
        help="Iterations for PNG --preview rasterization (default: 5)",
    )
    parser.add_argument("--json", action="store_true", dest="as_json", help="Emit JSON report")
    args = parser.parse_args()

    repo_root = Path(__file__).resolve().parent.parent
    deckc_bin = resolve_binary(repo_root, args.binary)
    version = subprocess.check_output([str(deckc_bin), "--version"], text=True).strip()
    binary_bytes = deckc_bin.stat().st_size

    with tempfile.TemporaryDirectory(prefix="deckc-bench-") as tmp:
        tmp_dir = Path(tmp)
        demo_pptx = tmp_dir / "demo.pptx"
        showcase_pptx = tmp_dir / "showcase.pptx"
        patched_pptx = tmp_dir / "patched.pptx"
        demo_grid = tmp_dir / "demo_grid.png"

        benchmarks = [
            (
                "check (4 slides, 0 errors)",
                "examples/demo.yaml",
                [str(deckc_bin), "check", "examples/demo.yaml", "--json"],
                args.runs,
                (0,),
            ),
            (
                "check (bad deck, catches E001/E003)",
                "examples/bad_deck.yaml",
                [str(deckc_bin), "check", "examples/bad_deck.yaml", "--json"],
                args.runs,
                (1,),
            ),
            (
                "build PPTX only (4 slides)",
                "examples/demo.yaml",
                [str(deckc_bin), "build", "examples/demo.yaml", "-o", str(demo_pptx)],
                args.runs,
                (0,),
            ),
            (
                "build PPTX from Markdown (4 slides)",
                "examples/slides.md",
                [str(deckc_bin), "build", "examples/slides.md", "-o", str(demo_pptx)],
                args.runs,
                (0,),
            ),
            (
                "build PPTX only (6 slides + PNG embed)",
                "examples/v02_showcase.yaml",
                [str(deckc_bin), "build", "examples/v02_showcase.yaml", "-o", str(showcase_pptx)],
                args.runs,
                (0,),
            ),
            (
                "build PPTX + PNG QA grid (4 slides)",
                "examples/demo.yaml --preview",
                [
                    str(deckc_bin),
                    "build",
                    "examples/demo.yaml",
                    "-o",
                    str(demo_pptx),
                    "--preview",
                    str(demo_grid),
                ],
                args.preview_runs,
                (0,),
            ),
            (
                "inspect existing .pptx (6 slides)",
                "showcase.pptx",
                [str(deckc_bin), "inspect", str(showcase_pptx), "--json"],
                args.runs,
                (0,),
            ),
            (
                "patch existing .pptx (lossless XML)",
                "examples/patch_demo.yaml",
                [
                    str(deckc_bin),
                    "patch",
                    str(showcase_pptx),
                    "--ops",
                    "examples/patch_demo.yaml",
                    "-o",
                    str(patched_pptx),
                ],
                args.runs,
                (0,),
            ),
            (
                "diff two .pptx decks (6 slides)",
                "showcase.pptx vs patched.pptx",
                [str(deckc_bin), "diff", str(showcase_pptx), str(patched_pptx), "--json"],
                args.runs,
                (0,),
            ),
        ]

        results = []
        for label, target, cmd, runs, codes in benchmarks:
            stats = time_cmd(cmd, repo_root, runs, allowed_codes=codes)
            results.append({"operation": label, "input": target, **stats})

        report = {
            "version": version,
            "binary_path": str(deckc_bin),
            "binary_bytes": binary_bytes,
            "binary_mb": round(binary_bytes / (1024 * 1024), 2),
            "system": {
                "os": f"{platform.system()} {platform.release()}",
                "arch": platform.machine(),
                "cpu": detect_cpu(),
            },
            "note": "End-to-end subprocess wall-clock time (includes OS process startup).",
            "results": results,
        }

    if args.as_json:
        print(json.dumps(report, indent=2))
        return

    print(f"# deckc Benchmark Report ({report['version']})")
    print(f"- **Machine:** {report['system']['cpu']} ({report['system']['os']} / {report['system']['arch']})")
    print(f"- **Binary size:** {report['binary_mb']:.2f} MB ({report['binary_bytes']:,} bytes)")
    print(f"- **Method:** End-to-end CLI wall-clock time via subprocess (1 warmup + N runs)")
    print()
    print("| Operation | Input | Median (ms) | p95 (ms) | Runs |")
    print("| :--- | :--- | ---: | ---: | ---: |")
    for row in results:
        print(
            f"| {row['operation']} | `{row['input']}` | **{row['median_ms']:.2f}** | {row['p95_ms']:.2f} | {row['runs']} |"
        )


if __name__ == "__main__":
    main()
