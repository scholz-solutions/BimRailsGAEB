"""Verify progress in another CPython thread during public document calls."""

import sys
from threading import Event, Thread
from time import perf_counter_ns

import bimrails_gaeb as gaeb


def progress(operation):
    ready, start = Event(), Event()
    times = []

    def witness():
        ready.set()
        start.wait()
        times.append(perf_counter_ns())

    thread = Thread(target=witness)
    thread.start()
    ready.wait()
    start.set()
    before = perf_counter_ns()
    try:
        windows = []
        for _ in range(128):
            begin = perf_counter_ns()
            operation()
            end = perf_counter_ns()
            windows.append((begin, end))
            if times or end - before > 500_000_000:
                break
    finally:
        thread.join()
    assert any(a < times[0] < b for a, b in windows), operation


def check(rows, root):
    fixtures = {
        (phase, kind): (xsd, path.read_bytes())
        for xsd, path, _, phase, _, kind, valid in rows
        if kind in {"scale", "scale-change"} and valid and path.stem.endswith("-2800")
    }
    source, data = fixtures["83", "scale"]
    schema = gaeb.Schema(source)
    doc = gaeb.Document(data)
    bid = gaeb.Document(fixtures["84", "scale"][1])
    changed = gaeb.Document(fixtures["83", "scale-change"][1])
    contract = gaeb.Document((root / "embedded/3.3-ok.X86").read_bytes())
    takeoffs = gaeb.Document((root / "files/sortsys/sortsys.x31").read_bytes())
    costs = gaeb.Document((root / "cost_approaches/3.3-52-values.xml").read_bytes())
    interval = sys.getswitchinterval()
    try:
        # Keep periodic interpreter switches outside the observation window.
        sys.setswitchinterval(60)
        progress(lambda: gaeb.Document(data))
        progress(lambda: schema.validate(doc))
        progress(doc.check_rules)
        progress(lambda: doc.decimals)
        progress(lambda: doc.convert("3.4"))
        progress(lambda: doc.derive("84", "2026-11-17", "AVA 1.0"))
        progress(lambda: doc.differences(changed))
        progress(lambda: doc.compare_bids([bid]))
        progress(lambda: doc.prepare_inquiry("2026-11-17", "AVA 1.0"))
        progress(lambda: contract.prepare_measurements("2026-11-17", "AVA 1.0"))
        progress(lambda: contract.check_measurements(takeoffs))
        progress(takeoffs.measurements)
        progress(costs.cost_approaches)
    finally:
        sys.setswitchinterval(interval)
    print("Python thread progressed within all thirteen document operations")
