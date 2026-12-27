# Tests

A client sends a tender, a bidder returns prices, and both rely on what is in the file.
These tests check that they can: nothing gets lost, the amounts are right, and other
programs accept the result. They cover versions 3.1 to 3.4 and all kinds of documents that the
library supports. The tests call the kinds by the numbers of their phases, as the official
schemas do. The [domain documentation](../../../docs/gaeb-schema/01-processes-and-phases.md)
explains the processes behind them.

## Running the tests

```bash
just test  # a few minutes on four cores; the same as in CI for a pull request
just fuzz  # ten times as many files

# A quick check of one version and phase:
uv run pytest bindings/python --examples 10 -k 3.4-2026-09-X83
```

The first run downloads the official schemas from gaeb.de, because their copyright does
not allow a copy in this repository.

Every run draws new files, also in CI. A pull request can therefore fail because of an
error that was already there. The error is still real, so please report or fix it. The
output shows the smallest file that causes it and a line starting with
`@reproduce_failure`, which
[repeats this case](https://hypothesis.readthedocs.io/en/latest/tutorial/replaying-failures.html)
on another computer.

## Rules for new tests

- **Use Hypothesis only.** [Hypothesis](https://hypothesis.readthedocs.io) draws files
  from the official schemas and searches for one that breaks a rule. Handwritten
  examples only cover the cases that somebody thought of.
- **Test what matters to users**, in the words of the domain. A test that can only be
  explained with the code does not belong here.
- **Prefer a few tests with a wide scope** to many that check a detail.
- **Compare with the official rules**, not with our own understanding of them.

## Exchanging a file

Code: [test_exchanging_a_file.py](test_exchanging_a_file.py)

### Nothing in a file is lost

A valid file has the same content after it is read and written again. Only the amounts
and measured quantities are recalculated, so the test checks the amounts by the rules
[below](#all-amounts-are-right-to-the-cent). A missing quantity that follows from a total and
a unit price is added.
The test compares every other element and attribute, for files that range from almost empty
to deeply nested ones with lots, long texts and tables, in UTF-8, UTF-16 or Windows-1252.
The full number of each category and item has to consist of the numbers in the file. The two
spellings of the same file format, `jpg` and `jpeg`, count as equal, lists without any
content may be missing, and neighbouring groups of items for master agreements may be
merged.

Without its format, each text of an item has the same words in the same lines and cells
as in the file, with the marks of list items and the answers of text complements.

The user can also save the document as any other version and kind, even if it contains
more than they allow. Nothing is missing when it is read again. If the official schema
allows the content, the file follows it exactly.

### A damaged file does no harm

A file that ends too early causes an error. Otherwise, half of an interrupted download
could pass for a complete bill of quantities. The library does not repair XML: it passes
on the errors of the XML parser. Any other damage causes an error too, or
the rest is read and can be saved, but it never crashes the program. The test cuts off a
valid file at a random position and replaces some characters there.

### Small errors in the XML are accepted

The test adds elements that GAEB does not know to a valid file, and small errors that the
XML parser accepts: a lone `&` in a text, `--` in a comment and text after the end. The
library reads the same content as without them.

## Working on a file

Code: [test_working_on_a_file.py](test_working_on_a_file.py)

### A new structure keeps all the work

Entries can be added, copied, removed and moved to any place that GAEB allows, in the bill
of a file or in a new one. All other entries stay unchanged and in their place. Every entry
has an identifier of its own, and a reference never leads to a wrong entry or to none, except
for that of a text to a source that was removed. Renumbering then gives every category and
item a unique number in ascending order. The test makes several random changes and compares
the bill with a simple list on which it makes the same changes.

## Calculating a bill

Code: [test_calculating_a_bill.py](test_calculating_a_bill.py)

### All amounts are right to the cent

Totals, discounts, markups and VAT follow from the quantities, prices and rates in the
document. The test draws bills with lots, titles, alternatives, change orders, markups,
discounts and several VAT rates, and uses prices that lead to half cents. In the phases 50
to 52, it adds cost elements, properties with formulas, cost approaches and items for master
agreements. The trade phases and time contracts are left out, because their files have no
calculated amounts. The test therefore puts the markups of a time contract into other files.

An order (86) also becomes an invoice. A discount that was agreed as an amount then has the
same share of the total, and so has the markup of a time contract, which becomes a discount.
The invoice also bills the approved change orders in the package, with the discounts of each
order, but not the rejected ones. It lists the earlier invoices, and that for a call order has
the prices of the contract.

A bid (84) made from a bill has the same amounts, also after a change of a price, a
quantity, a discount or the structure. Its file lacks the marks for alternatives and the
like, but only the items that count have a total in it. So the amounts are the same after
the file is read, and also after another price is entered or the bid becomes an order. The
price comparison shows the prices of the cost estimate and of the bid, in which the same items
count as in the tender.

If one of the results in the file is changed, `notices` says that it deviates.

[gaeb_amounts.py](gaeb_amounts.py) checks the file as its recipient would: each amount has
to follow from the figures next to it and one level below it.

### All quantities follow from the takeoff

The quantity of an item is the result of its measurement rows (Aufmaßzeilen), whatever
the file says, and `notices` reports another result in the file. An invoice bills the same
quantities if the rows are spread over two files, and adds a quantity without rows. The schemas only require 80 characters per
row, so [gaeb_takeoffs.py](gaeb_takeoffs.py) draws rows with every formula of the official rules
REB 23.003, and with references, subtotals and errors. It draws each row together with a
function for its result and calculates with 50 digits. So the test never has to read a row
and cannot misunderstand one in the same way as the library.

## Transforming a file

Code: [test_transforming_a_file.py](test_transforming_a_file.py)

### Only what has no place is left out

A document made from another one, or converted to another version, contains everything that is allowed there and
nothing else, and the library reports everything it leaves out. In particular, a tender
never contains prices, because bidders must not see the client's estimate, and an entry
that the client has dropped does not come back as a normal one. The new file does not name
the program and the certificate of the old one. What belongs to a change order that the client
has not approved is neither measured nor called nor billed.

Apart from these exceptions, the discounts of a new invoice and the markup on hourly work, the
result is the same if the user has already changed the kind. This is not checked for an invoice
that becomes a bid, because other entries count in it.

The test removes the reported entries from the original and compares the rest. It also
puts one of them back and checks that the official schema then rejects the file. The
schemas of version 3.1 are too permissive for this second check. It also leaves out two
changes that all schemas allow but other rules of GAEB require: the names of the old program,
and the discounts of an invoice, which have to be percentages.

If the new file needs more than the old one contains, such as the client of an order,
the library does not add it. The test therefore uses the official schema in a form in
which nothing is required. The library never cuts off a text, so texts and numbers may be
longer than allowed.

`notices` reports both. The test compares it with the official schema: there are notices
exactly if the schema rejects the file. It checks this again with one mistake in the file:
an element is missing, is there several times, or has a wrong text, such as a date that does
not exist. The schemas do not say that an ordinal number may occur only once in a bill of
quantities, so the test counts the numbers itself. For a bid, the test also compares the
prices, percentages and text complements that `notices` calls unanswered with the gaps in the
file.

### The order has the work of the tender and the prices of the bid

A bid contains prices but hardly any descriptions, so the client has to combine it with
the tender. The order then has exactly the prices, products and texts of the bidder, and
everything else is as in the tender. The bidder may use another version than the client,
and write the ordinal numbers with more leading zeros. In a time contract, the bidder sets
markups instead of most prices. In an alternative bid, items are also changed, added and
dropped. The package also contains an older tender and one for something else.

### A change applies everywhere and to nothing else

A change to all prices, quantities or cities reaches every one of them, on every level of
the bill, and changes nothing else. The same applies to a change in a single category or
item. The test makes the same change directly in the XML and compares the results.

## What is not tested

- **Whether a field has the right name.** The schemas say what is allowed, not what it
  means.
- **Speed**, because tests with time limits fail at random on slow machines.
- **Digital signatures and other processes**, such as the room book. The library does not
  support them.
