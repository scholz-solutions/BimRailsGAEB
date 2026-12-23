# Tests

A GAEB file is one step in a business transaction: a client sends a tender, a
bidder returns prices, both rely on what the file says
([more about the process](../../../docs/gaeb-schema/processes/bill-of-quantities.md)).
The tests check what the parties rely on. How they do it is in the code; this
page says what they promise and why that matters.

## Overview

| What happens to a file | What we promise | Without this test |
| --- | --- | --- |
| [**It comes from a partner**](#a-file-comes-from-a-partner) | [Nothing in the file is lost](#nothing-in-the-file-is-lost) | An item, a price or a text could be missing, and nobody sees it |
| | [A broken file is noticed](#a-broken-file-is-noticed) | Half a bill of quantities could pass as a complete one |
| [**It goes to a partner**](#a-file-goes-to-a-partner) | [The partner gets a valid file](#the-partner-gets-a-valid-file) | The partner's software rejects the file, e.g. on the day the bids are due |
| [**It is saved as another version or phase**](#a-file-is-saved-as-another-version-or-phase) | [The content stays the same](#the-content-stays-the-same) | An entry could end up in the wrong place in the other version |

All four hold for tender and award, phases 80 to 87, in the versions 3.1 to 3.4.

## A file comes from a partner

### Nothing in the file is lost

**Promise:** Everything that is in a valid file is there after reading it, and it
is unchanged when the file is saved again.

**Why it matters:** This is what the library is for. A lost quantity or a price at
the wrong item is worse than an error message, because it goes unnoticed until the
invoice.

**What the test does:** It makes up valid files, from almost empty ones to ones with
lots, sections, alternative items, long texts and tables. It writes them the way
different programs do, because no two of them write a file alike. Then it reads and
saves each one and compares every single entry.

**Code:** [test_receiving_a_file.py](test_receiving_a_file.py)

### A broken file is noticed

**Promise:** A file that is incomplete, damaged, or of an unknown version or phase
gives an error. Any other file can be opened, even if it does not follow all GAEB
rules.

**Why it matters:** A download that broke off must not look like a short bill of
quantities. On the other hand, many programs do not follow all rules, and users
still have to be able to open such files.

**What the test does:** It takes a valid file and damages it: something is cut out,
or something is added that does not belong there.

**Code:** [test_receiving_a_file.py](test_receiving_a_file.py)

## A file goes to a partner

### The partner gets a valid file

**Promise:** Whatever a program enters, the file follows the GAEB rules and contains
everything that was entered. If that is not possible, no file is written, and the
error says which entry is the reason.

**Why it matters:** The sender has to learn about a mistake, not the partner. For
example, a tender must not contain prices, and a unit price needs a number.

**What the test does:** It changes one entry after the other as a program or a user
might get it wrong: an entry is missing, is there twice, is too long, or belongs to
another phase. The official GAEB rules decide whether the result is valid.

**What it found:** In a wage change, an entry without a factor silently got the
factor of the next one.

**Code:** [test_handing_over_a_file.py](test_handing_over_a_file.py)

## A file is saved as another version or phase

### The content stays the same

**Promise:** If the content is also allowed in the other version or phase, it is
saved there unchanged. If not, no file is written.

**Why it matters:** Partners use programs of different ages, so a file often has to
be saved in an older version. The versions store some entries in different places.

**What the test does:** It saves a file as another version or phase, mostly as the
next step of an award, and compares the content. For example, a pre-tender estimate
with prices must not become a tender.

**What it does not do:** The library does not turn one phase into another yet: it
does not leave out prices or take over the bidder's ones. So there is nothing to
test there.

**Code:** [test_changing_version_or_phase.py](test_changing_version_or_phase.py)

## Rules for tests

- **Only Hypothesis tests are allowed.** Nobody writes examples by hand.
  [Hypothesis](https://hypothesis.readthedocs.io) makes up files and looks for one
  that breaks a promise.
- **A test stands for a promise to the user**, in the words of the domain. A test
  that can only be explained with the code does not belong here.
- **The official GAEB rules decide**, not our own understanding of them.
- **No test without a reason of its own.** A new one has to find a mistake that the
  others miss.

## What is not tested

- **Whether we named an entry correctly.** The official rules say what is allowed,
  not what it means.
- **Speed**, because such tests fail by chance on slow machines.
- **Other processes**, such as invoice or quantity determination, and digital
  signatures. The library does not support them.

## Running

`just test` takes a few minutes and is what CI runs. It makes up the same files
every time there. It can miss a mistake that concerns a single entry in a single
phase, so run `just fuzz` before a release: it tries many more files and takes about
an hour. The first run downloads the official rules from gaeb.de.
