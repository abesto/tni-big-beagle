"""Summarize completed F3, F4, F5, F6 or F8 profiler runs."""
from pathlib import Path
import re
import sys
from collections import defaultdict
from statistics import median

def values(line):
    return {k: int(v) for k, v in re.findall(r"(\w+)=(-?\d+)", line)}

def sessions(lines):
    run = []
    pending = None
    for line in lines:
        if "perf phase=" in line:
            pending = values(line)
            if pending["phase"] == 0:
                run = []
        elif "measured budget=" in line and pending is not None:
            run.append(pending | values(line))
            pending = None
        elif "benchmark finished" in line:
            assert [r["phase"] for r in run] == [0, 1, 2, 3]
            assert [r["budget"] for r in run] == [4000, 6000, 6000, 4000]
            assert len({r["open"] for r in run}) == 1
            yield run
            run = []

def matrix(lines):
    print("| Speed | Budget | FPS | Reads/s | Passes/s | Timers/s | Network/s | Details/s | Network slots | Detail slots | Mean ms | p95 ms | Max ms |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    seen = set()
    for run in sessions(lines):
        speeds = {r["speed_milli"] for r in run}
        assert len(speeds) == 1 and run[0]["open"] == 0
        speed = speeds.pop()
        assert speed not in seen
        seen.add(speed)
        for budget in (4000, 6000):
            rows = [r for r in run if r["budget"] == budget]
            def total(key):
                return sum(r[key] for r in rows)
            def coverage(key):
                if not total("eligible"):
                    return "—"
                return f'{100*total(key)/total("eligible"):.1f}%'
            seconds = total("us") / 1e6
            rates = " | ".join(f"{total(k)/seconds:.2f}" for k in
                               ("frames", "reads", "passes", "timers", "network", "details"))
            p95 = sorted(r["p95"]/1000 for r in rows)
            print(f"| {speed/1000:g}× | {budget} | {rates} | {coverage('covered')} | {coverage('detailed')} | "
                  f"{total('sum_us')/total('callbacks')/1000:.2f} | {p95[0]:.2f}–{p95[1]:.2f} | "
                  f"{max(r['max'] for r in rows)/1000:.2f} |")
    # The archived first sweep used an SDK-only 8x stress test.
    common = {125, 250, 500, 1000, 2000, 4000}
    if any("Matrix starting" in line for line in lines):
        assert seen in (common | {6000}, common | {8000}), seen
    else:
        assert len(seen) == 1, seen

def stages(lines):
    window = None
    timing = None
    for line in lines:
        if "passive us=" in line or "perf phase=" in line:
            window = values(line)
            timing = None
        elif "stages phase=" in line:
            timing = values(line)
        elif "measured budget=" in line and window and timing:
            row = window | timing | values(line)
            fps = row["frames"] * 1e6 / row["us"]
            costs = " ".join(f"{k}={row[k + '_us']/row['callbacks']:.1f}"
                             for k in ("setup", "worker", "pack", "ui"))
            print(f"{row['speed_milli']/1000:g}x budget={row['budget']} open={row['open']} "
                  f"FPS={fps:.2f} mean us/callback {costs}")
            window = timing = None

def save_stages(lines):
    """Join the callback to TNI's surrounding log without assuming its time is additive."""
    kind = "unknown"
    transport = {}
    groups = defaultdict(list)
    for line in lines:
        if "save_budget_begin" in line:
            transport = {}
        elif "save_base64 native=" in line:
            transport = values(line)
        elif "creating save " in line:
            slot = line.split("creating save ", 1)[1].replace("\\", "/").rsplit("/", 1)[-1]
            kind = "autosave" if slot.startswith("Autosave Day ") else "manual"
        elif "save_stages version=" in line:
            r = values(line)
            info, transport = transport, {}
            try:
                times = [r[k + "_us"] for k in ("encode", "base64", "dictionary", "tail", "hash")]
                if min(times) < 0 or sum(times) != r["total_us"]:
                    raise ValueError
                pack, encode = r["pack_ins"], r["encode_ins"]
                share = f"{pack / encode:.1%}" if 0 <= pack <= encode and encode else "n/a"
                label = "replay" if r["replay"] else "live"
                if r["truncated"]:
                    label += " truncated"
                net = (r["total_us"] - r["hash_us"]) / 1000
                print(f"BB {kind} v{r['version']} {label}, budget {r['budget']}, "
                      f"speed {r['speed_milli']/1000:g}x, sampling paused={r['paused']}, "
                      f"{r['raw']:,} → {r['wire']:,} bytes, {r['dirty']}/{r['records']} repacked "
                      f"({share} of encode instructions)")
                print("  " + " | ".join(f"{name} {t/1000:.2f}" for name, t in zip(
                    ("encode", "Base64", "dictionary", "tail", "fingerprint"), times))
                    + f" | total {r['total_us']/1000:.2f} ms | excluding fingerprint {net:.2f} ms")
                encoder = ""
                if info:
                    encoder = " Godot" if info["native"] else " fallback"
                    print(f"  Base64{encoder} | native attempt {info['native_us']/1000:.2f} ms"
                          f" | first-save check {info['check_us']/1000:.2f} ms")
                if label == "live" and not info.get("checked"):
                    groups[kind, r["version"], r["budget"], r["speed_milli"], r["paused"], encoder].append(net)
            except (KeyError, ValueError):
                print("Incomplete or inconsistent save stages")
        elif "[save]" in line and (" nodes over " in line or "export " in line):
            print("  TNI " + kind + " " + line.split("[save]", 1)[1].strip())
            if "export " in line:
                kind = "unknown"
    for (kind, version, budget, speed, paused, encoder), samples in groups.items():
        print(f"BB {kind} v{version}{encoder} {budget}/s {speed/1000:g}x paused={paused} n={len(samples)} "
              f"excluding fingerprint median {median(samples):.2f} ms, max {max(samples):.2f} ms")


def save_budgets(lines):
    pending = False
    for line in lines:
        if "sandbox_budget units=" in line:
            row = values(line)
            units = row["units"]
            cap = f"{units << 20:,} instructions/call" if units > 0 else "no positive instruction cap"
            print(f"Sandbox {cap}, timeouts={row['timeouts']}")
        elif "save_budget_begin " in line:
            if pending:
                print("Previous save has no completion sample")
            pending = True
        elif "save_budget completed=" in line:
            pending = False
            row = values(line)
            delta = row["timeouts_after"] - row["timeouts_before"]
            if not row["completed"]:
                print(f"Save interrupted, timeout counter change={delta}")
                continue
            end = row["end"]
            used = end - row["start"]
            hashed = row["hash_end"] - row["hash_start"]
            limit = row["units"] * (1 << 20)
            info = f"Save {row['bytes']:,} binary bytes, {row['us']/1000:.2f} ms, timeout counter change={delta}"
            if not 0 <= hashed < used or end <= 0:
                print(info + ", instruction counter unavailable")
                continue
            print(info + f", export={used:,} incl. fingerprint={hashed:,}")
            if limit > 0 and end <= limit:
                print(f"  At final sample {end:,}/{limit:,} ({100*end/limit:.2f}%), "
                      f"{limit-end:,} instructions remaining")
            elif limit > 0:
                print("  Counter exceeds configured limit, cannot establish headroom")
            else:
                print("  No positive instruction cap reported")
    if pending:
        print("Save started without a completion sample. Check the next game tick and timeout log.")


def bridge(lines, experiment=0):
    refs = "Refs starting" in lines[0]
    mode = "cached" if refs else "fast"
    complete = "Refs complete" if refs else "Bridge complete"
    if experiment:
        mode = "mode"
        complete = ("Lifetime" if experiment == 1 else "Timeout") + " complete"
    rows = []
    markers = ("ecalls phase=", "perf phase=", "stages phase=", "measured budget=")
    if experiment:
        markers = ("watch phase=", *markers)
    pending = {}
    index = 0
    for line in lines:
        if complete in line:
            break
        if not any(m in line for m in markers):
            continue
        fields = values(line)
        if markers[index] not in line or any(fields[k] != pending[k] for k in fields.keys() & pending.keys()):
            raise ValueError("Out of order or inconsistent bridge records")
        pending.update(fields)
        index = (index + 1) % len(markers)
        if not index:
            rows.append(pending)
            pending = {}
    else:
        raise ValueError("Incomplete bridge run")
    expected = [(speed, phase, fast, 4000, 0, 1) for speed in (125, 1000, 6000)
                for phase, fast in enumerate((0, 1, 1, 0))]
    if experiment:
        expected = [(speed, phase, fast*experiment, b, o, c) for speed, phase, fast, b, o, c in expected]
        for row in rows:
            if row['experiment'] != experiment or row['fast'] != 1 or row['cached']:
                raise ValueError("Mixed signal experiments")
    if refs and any(r["fast"] != 1 for r in rows):
        raise ValueError("Reference comparison requires bridge optimisations")
    keys = ("speed_milli", "phase", mode, "budget", "open", "compare")
    if pending or [tuple(r[k] for k in keys) for r in rows] != expected:
        raise ValueError("Expected 12 closed-panel 4k bridge windows in ABBA order")

    if experiment:
        return rows
    groups = defaultdict(list)
    for row in rows:
        groups[row["speed_milli"], row[mode]].append(row)
    print("Speed Path FPS Reads/s Network/s Details/s Network% Detail% Setup+worker_us Total_us p95_us "
          "Godot/cb Native/cb Property/cb Method/cb ArrayAt/cb ArrayLen/cb Dict/cb Godot/read",
          "Controller(H/M/invalid) Timer(H/M/invalid)" if refs else "")
    for (speed, fast), pair in groups.items():
        def total(key):
            return sum(r[key] for r in pair)
        seconds = total("us") / 1e6
        count = total("callbacks")
        rates = [f"{total(k)/seconds:.2f}" for k in ("frames", "reads", "network", "details")]
        coverage = [f"{100*total(k)/total('eligible'):.2f}" if total("eligible") else "—"
                    for k in ("covered", "detailed")]
        calls = [f"{total(k)/count:.2f}" for k in
                 ("godot", "native", "property", "method", "array_at", "array_len", "dictionary")]
        p95 = sorted(r["p95"] for r in pair)
        counts = ["/".join(str(total(f"{key}_{suffix}")) for suffix in ("hits", "misses", "invalid"))
                  for key in ("ctrl", "timer")] if refs else []
        print(f"{speed/1000:g}×", mode if fast else "base", *rates, *coverage,
              f"{(total('setup_us')+total('worker_us'))/count:.1f}", f"{total('sum_us')/count:.1f}",
              f"{p95[0]}–{p95[1]}", *calls, f"{total('godot')/total('reads'):.3f}", *counts)


def signal_report(rows):
    groups = defaultdict(list)
    for row in rows:
        groups[row["experiment"], row["speed_milli"], row["mode"]].append(row)
    print("Experiment Speed Path FPS Reads/s Network/s Details/s Network% Detail% Godot/cb Native/cb "
          "Worker+setup_us Tick_us P95_us Hits Refresh Events Merged Taken Errors Exits Stale")
    for (experiment, speed, mode), pair in groups.items():
        def total(key):
            return sum(r[key] for r in pair)
        seconds = total("us") / 1e6
        count = total("callbacks")
        rates = [f"{total(k)/seconds:.2f}" for k in ("frames", "reads", "network", "details")]
        coverage = [f"{100*total(k)/total('eligible'):.2f}" if total("eligible") else "—"
                    for k in ("covered", "detailed")]
        p95 = sorted(r["p95"] for r in pair)
        counters = [total(k) for k in ("hits", "refresh", "events", "merged", "taken", "errors", "exits", "stale")]
        print("Lifetime" if experiment == 1 else "Timeout", f"{speed/1000:g}×", "on" if mode else "off",
              *rates, *coverage, f"{total('godot')/count:.2f}", f"{total('native')/count:.2f}",
              f"{(total('setup_us')+total('worker_us'))/count:.1f}", f"{total('sum_us')/count:.1f}",
              f"{p95[0]}–{p95[1]}", *counters)


def report(lines):
    if any("save_stages version=" in line for line in lines):
        save_stages(lines)
        if not any("save_budget" in line or "stages phase=" in line for line in lines):
            return
    signals = [i for i, line in enumerate(lines) if "Lifetime starting" in line]
    if signals:
        run = lines[signals[-1]:]
        second = next((i for i, line in enumerate(run) if "Timeout starting" in line), None)
        if second is None:
            raise ValueError("No timeout run")
        return signal_report(bridge(run[:second], 1) + bridge(run[second:], 2))
    starts = [i for i, line in enumerate(lines) if "Bridge starting" in line or "Refs starting" in line]
    if starts:
        return bridge(lines[starts[-1]:])
    if any("save_budget" in line or "sandbox_budget" in line for line in lines):
        save_budgets(lines)
        if not any("stages phase=" in line or "benchmark finished" in line for line in lines):
            return
    if any("stages phase=" in line for line in lines):
        stages(lines)
        if not any("benchmark finished" in line for line in lines):
            return
    if any("Matrix starting" in line for line in lines) or (
        sum("benchmark finished" in line for line in lines) == 1
        and any("measured budget=" in line and "eligible=" in line for line in lines)
        and all("open=0" in line for line in lines if "perf phase=" in line)
    ):
        return matrix(lines)
    groups = defaultdict(list)
    for run in sessions(lines):
        for row in run:
            groups[row["open"], row["budget"]].append(row)
    if not groups:
        sys.exit("No complete F6 run")
    print("| Open | Budget | Seconds | FPS | Reads/s | Passes/s | Network/s | Mean µs | p95 range µs | Max µs |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for (opened, budget), rows in sorted(groups.items()):
        def total(key):
            return sum(r[key] for r in rows)
        seconds = total("us") / 1e6
        rates = " | ".join(f"{total(k)/seconds:.2f}" for k in ("frames", "reads", "passes", "network"))
        p95 = [r["p95"] for r in rows]
        print(f"| {opened} | {budget} | {seconds:.2f} | {rates} | "
              f"{total('sum_us')/total('callbacks'):.1f} | {min(p95)}–{max(p95)} | "
              f"{max(r['max'] for r in rows)} |")

if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    lines = Path(sys.argv[1]).read_text(encoding="utf-8-sig").splitlines()
    if "--saves" in sys.argv[2:]:
        save_stages(lines)
        save_budgets(lines)
    else:
        report(lines)