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
        for _ in range(128):
            operation()
            if times or perf_counter_ns() - before > 500_000_000:
                break
        after = perf_counter_ns()
    finally:
        thread.join()
    assert before < times[0] < after, operation


def check(rows):
    fixtures = {
        phase: (xsd, path.read_bytes())
        for xsd, path, _, phase, _, kind, valid in rows
        if kind == "scale" and valid and path.stem.endswith("-2800")
    }
    source, data = fixtures["83"]
    schema = gaeb.Schema(source)
    doc = gaeb.Document(data)
    bid = gaeb.Document(fixtures["84"][1])
    interval = sys.getswitchinterval()
    try:
        # Keep periodic interpreter switches outside the observation window.
        sys.setswitchinterval(60)
        progress(lambda: gaeb.Document(data))
        progress(lambda: schema.validate(doc))
        progress(doc.check_rules)
        progress(lambda: doc.convert("3.4"))
        progress(lambda: doc.compare_bids([bid]))
    finally:
        sys.setswitchinterval(interval)
    print(
        "Python thread progressed during read, validation, rule checks, conversion and pricing"
    )
