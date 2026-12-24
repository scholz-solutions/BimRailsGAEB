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
| [**It is worked on**](#a-file-is-worked-on) | [Each phase can be reached step by step](#each-phase-can-be-reached-step-by-step) | Work gets lost in between, or the file is never accepted |
| | [A new structure keeps all the work](#a-new-structure-keeps-all-the-work) | An item disappears when it is moved to another section |
| | [All amounts are right to the cent](#all-amounts-are-right-to-the-cent) | A bidder offers a wrong total, or the tax office refuses the VAT |
| [**It goes to a partner**](#a-file-goes-to-a-partner) | [Everything in a document is in the file](#everything-in-a-document-is-in-the-file) | The partner gets less than the sender sees, or their software rejects the file |
| [**It becomes the next one**](#a-file-becomes-the-next-one) | [Only what has no place is left out](#only-what-has-no-place-is-left-out) | A bidder sees the estimated prices, or a quantity disappears on the way to an older version |
| | [The order has the work of the tender and the prices of the bid](#the-order-has-the-work-of-the-tender-and-the-prices-of-the-bid) | The contractor builds something else than was tendered, or for another price |
| | [A change applies everywhere and to nothing else](#a-change-applies-everywhere-and-to-nothing-else) | A new price is missing in one lot, or changes a quantity |

All of them hold for tender and award, phases 80 to 87, in the versions 3.1 to 3.4.

## A file comes from a partner

### Nothing in the file is lost

**Promise:** Everything that is in a valid file is still there, unchanged, when the
file is saved again. Only the amounts are calculated anew.

**Why it matters:** This is what the library is for. A lost quantity or a price at
the wrong item is worse than an error message, because it goes unnoticed until the
invoice.

**What the test does:** It makes up valid files, from almost empty ones to ones with
lots, sections, alternative items, long texts and tables. It reads and saves each
one and compares every single entry.

**Code:** [test_exchanging_a_file.py](test_exchanging_a_file.py)

### A broken file is noticed

**Promise:** A damaged file gives an error.

**Why it matters:** A download that broke off must not look like a short bill of
quantities.

**What the test does:** It takes a valid file, cuts something out and adds
characters that do not belong there.

**Code:** [test_exchanging_a_file.py](test_exchanging_a_file.py)

## A file is worked on

A bidder gets a tender, makes it a bid at once and fills in the prices over some
days. A planner moves items to other sections until the structure is right.

### Each phase can be reached step by step

**Promise:** Every phase can become every other one, in every version. The phase may
be changed first, and what is missing added later, in any order. The work can be
saved in between. When all is there, the official rules accept the file.

**Why it matters:** Nobody fills in a bid in one go. Until it is complete it is no
valid file, and still nothing of it may get lost.

**What the test does:** It takes a file of any version and phase, changes the phase
and adds one missing thing after the other. After each step it saves the file and
opens it again. It also changes the phase at the end instead: the file is the same.

**What it does not do:** Another version may allow only shorter texts. Then somebody
has to shorten them; the library never cuts off a text.

**Code:** [test_working_on_a_file.py](test_working_on_a_file.py)

### A new structure keeps all the work

**Promise:** Entries can be added, removed and moved, with everything in them, to any
place that GAEB has for them. All others stay as they are and where they are. After
that, new numbers make each entry unique again, in ascending order.

**Why it matters:** The structure of a bill changes until it goes out. A section that
loses an item on the way costs money later.

**What the test does:** It makes several random changes to a tender and compares the
bill with a simple list on which it does the same.

**Code:** [test_working_on_a_file.py](test_working_on_a_file.py)

### All amounts are right to the cent

**Promise:** Totals, discounts, markups, VAT and gross totals always follow from the
quantities, prices and rates in the document, with commercial rounding. What the
user sees is what the partner gets.

**Why it matters:** Nobody checks the sum of a thousand items by hand. And VAT is
easily a cent off if each item is rounded instead of the sum.

**What the test does:** It makes up bills with lots, titles, alternatives, markups,
discounts and several VAT rates, with prices that lead to half cents. A second
calculation in the test, written on its own and with exact fractions, has to come to
the same amounts.

**Code:** [test_calculating_a_bill.py](test_calculating_a_bill.py)

## A file goes to a partner

### Everything in a document is in the file

**Promise:** A file has everything that is in the document, also if the document is
not complete yet. If the official rules allow the content in the chosen version and
phase, the file follows them exactly.

**Why it matters:** The sender must be able to save at any time and to rely on what
they see. And partners use programs of different ages, so a file often has to be
saved in an older version.

**What the test does:** It takes the content of a file of any version and phase,
saves it as another one and reads it again.

**Code:** [test_exchanging_a_file.py](test_exchanging_a_file.py)

## A file becomes the next one

A cost estimate becomes a tender, a tender a bid, and both become an order. And
each of them may have to be in another version, because the partner's program is
older or newer.

### Only what has no place is left out

**Promise:** In another version or phase, a file has everything that is allowed
there. What is not is left out, and the library names each such entry. A tender
never has prices.

**Why it matters:** Estimated prices in a tender are a gift to the bidders. An entry
that disappears without a word is as bad: nobody knows that something has to be told
in another way.

**What the test does:** It turns a file of any version and phase into another one.
Then it takes the original, removes what the library has named, and compares every
entry that is left. It also puts one of the named entries back and checks that the
official rules refuse the file then: so it was right to leave it out.

**What it does not do:** The next file may need something that the first one does not
have, such as the client of an order. The library does not make it up.

**Code:** [test_transforming_a_file.py](test_transforming_a_file.py)

### The order has the work of the tender and the prices of the bid

**Promise:** The bidder can answer every tender. If the client accepts the bid, the
order has exactly the prices, products and texts of the bidder. All else is as in the
tender.

**Why it matters:** A bid has prices but hardly any descriptions, so the client has to
join both files. A price at the wrong item is a wrong contract.

**What the test does:** It makes a bid out of a tender, fills in prices, products and
texts, sends it as a file, also of another version, and makes the order from both.

**Code:** [test_transforming_a_file.py](test_transforming_a_file.py)

### A change applies everywhere and to nothing else

**Promise:** Whoever changes all prices, quantities or cities reaches each of them, on
every level of the bill, and changes nothing else.

**Why it matters:** Items are nested in lots, sections and sub-descriptions. A program
that has to look for them itself easily misses some.

**What the test does:** It makes the same change with the library and in the file
itself, and compares.

**Code:** [test_transforming_a_file.py](test_transforming_a_file.py)

## Rules for tests

- **Only Hypothesis tests are allowed.** Nobody writes examples by hand.
  [Hypothesis](https://hypothesis.readthedocs.io) makes up the files from the
  official GAEB schemas and looks for one that breaks a promise.
- **Few tests that promise a lot** are better than many that check a detail.
- **A test stands for a promise to the user**, in the words of the domain. A test
  that can only be explained with the code does not belong here.
- **The official GAEB rules decide**, not our own understanding of them.

## What is not tested

- **Wrong entries**, such as a date that does not exist. The library does not validate
  files. Only our tests use the official rules, to check the library itself.
- **Files written in unusual ways**, such as with additions of a vendor.
- **Whether we named an entry correctly.** The official rules say what is allowed,
  not what it means.
- **Speed**, because such tests fail by chance on slow machines.
- **Other processes**, such as invoice or quantity determination, and digital
  signatures. The library does not support them.

## Running

`just test` takes a few minutes and is what CI runs. `just fuzz` tries ten times as
many files. The first run downloads the official schemas from gaeb.de, because their
copyright does not allow a copy here.

Every run makes up new files, in CI too. So a pull request can fail because of a
mistake that was there before. That is intended: the mistake is real. The output
shows the smallest file that causes it, and a line starting with
`@reproduce_failure` that [repeats exactly this
case](https://hypothesis.readthedocs.io/en/latest/tutorial/replaying-failures.html)
on another computer.
