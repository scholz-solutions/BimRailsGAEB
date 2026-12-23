# Tests

GAEB files carry prices and quantities. The worst fault of this library is
therefore one that nobody sees: content that gets lost or changed, or a file
that the software of the business partner refuses. The tests look for these
faults.

## Rules

- Only [Hypothesis](https://hypothesis.readthedocs.io) tests are allowed. There
  are no unit tests, no doctests and no tests with files written by hand. This
  holds for the Rust code too; the tests reach it through the Python package.
- A test states a rule that holds for every GAEB file. Hypothesis looks for a
  file that breaks it, and reduces what it finds to a small one.
- The library never decides whether it is right. The official XSDs do, and
  libxml2, which shares no code with it.
- A test stays only as long as it finds a fault that no other test finds. The
  sections below name such faults.

## Overview

| Group | Test | Rule |
| --- | --- | --- |
| [Reading](#reading) | [`test_every_notation_is_read_completely`](#test_every_notation_is_read_completely) | A valid file comes out as it went in, however its XML is written |
| | [`test_only_gaeb_files_are_read`](#test_only_gaeb_files_are_read) | What is no GAEB file is an error, all else can be read |
| [Writing](#writing) | [`test_a_change_is_written_valid_or_refused`](#test_a_change_is_written_valid_or_refused) | Whatever a program changes, no invalid file is written and nothing is lost |
| | [`test_version_and_phase_can_be_changed`](#test_version_and_phase_can_be_changed) | The same content means the same in every version and phase |

Each test runs for each of the 37 combinations of version and phase.

## Reading

In `test_reading.py`: from the file to the model.

### `test_every_notation_is_read_completely`

**What for:** This is the core of the library: a file is read and written
without loss. Programs write the same content in different ways, so all of them
have to give the same result.

**What it does:** It draws a valid document and some notations, e.g. a prefix,
CDATA, comments, elements of a vendor or text without `span`. It reads the file,
builds every object again in Python from its fields, and writes the copy. The
result has to be Canonical XML and equal the original byte for byte. Only the
white space that `read_str` drops by its documentation may differ.

**What only this test finds:** an element or attribute that is missing in the
model, or read from or written to the wrong place; a wrong order; wrong
escaping; a notation that is not understood; a class or field that Python cannot
use.

### `test_only_gaeb_files_are_read`

**What for:** Half a file, e.g. after an aborted download, must not pass as a
complete one. A deeply nested file must not crash the program.

**What it does:** It damages a valid file at some places: it cuts something out
or puts something in. If libxml2 cannot read the result, it is nested deeper
than 64 elements, or its version or phase is missing or unknown, `read_str` has
to raise `ValueError`. Otherwise it has to read the file, even if the XSD does
not allow it.

**What only this test finds:** broken XML that is read without an error, a
missing limit of the depth, and a guessed version or phase.

## Writing

In `test_writing.py`: from the model to the file.

### `test_a_change_is_written_valid_or_refused`

**What for:** Programs create and change documents. If they make a mistake, they
have to learn it from the library, not from the business partner.

**What it does:** It changes a document at many places, each time only one: it
empties the place, doubles it, sets a value just outside of what is allowed, or
takes the value of another place or of a document of another version and phase.
If the library writes the result, it has to be valid by the XSD, every reference
needs its target, and reading it again has to give all texts at their places.
If it refuses, the error has to name a place that fits: one the schema does not
know if it says "not allowed", else one it knows.

**What only this test finds:** a missing or wrong rule in the annotations of the
model, content that is lost without an error, and errors that lead to the wrong
place.

### `test_version_and_phase_can_be_changed`

**What for:** A document has to be usable in another version or phase, e.g. a bid
that is made from an invitation to tender.

**What it does:** It reads a document, sets another version and phase, and writes
it. The test makes the same change in the XML. If that is valid by the XSD of the
other version, the library has to write exactly this file, else it has to refuse.

**What only this test finds:** a field that has another meaning in one version.
Reading and writing would then agree within the version, so no other test
notices. It also finds a rule that is too strict.

## What is not tested

- **Whether a field has the right name**, e.g. that `bidder_number` is the number
  of the bidder. The XSD says what is valid, not what it means.
- **Speed.** Time limits fail by chance on slow machines.
- **Valid spellings that only a program can produce**, e.g. a date with white
  space around it: the library may refuse them, but must not write anything
  invalid.
- **The digital signature** of version 3.1, which the library does not support.

## Running

| Command | What it does |
| --- | --- |
| `just test` | 30 documents per test, version and phase, in a few minutes |
| `just fuzz` | 500 instead, in about an hour |
| `just fuzz 2000 -k 2026-09-X83` | Even more for one version and phase |

In CI every run draws the same documents, so a test does not fail by chance.
Local runs draw new ones. If a test fails, Hypothesis prints the smallest file
it found, and tries it again first in the next run.

The first run downloads the XSDs from gaeb.de into the pytest cache.

## Helpers

| File | Content |
| --- | --- |
| `gaeb_schemas.py` | The XSDs: download, versions and phases, what is valid |
| `gaeb_documents.py` | Draws valid documents from an XSD |
| `gaeb_notations.py` | Writes a document in other notations |
| `gaeb_model.py` | Copies and changes the objects of the library |
| `gaeb_xml.py` | Canonical XML by libxml2 |
