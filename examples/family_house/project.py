"""The parties of the project, and how they send each other files."""

from collections import defaultdict
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path

import bimrails_gaeb as gaeb
import display

# The number that GAEB gives each kind of document. It is also the end of the file name.
PHASES = {
    "quantity determination": "31",
    "cost catalogue": "50",
    "cost determination": "51",
    "calculation": "52",
    "catalogue": "80",
    "specification": "81",
    "cost estimate": "82",
    "tender": "83",
    "bid": "84",
    "alternative bid": "85",
    "order": "86",
    "order confirmation": "87",
    "time contract tender": "83Z",
    "time contract bid": "84Z",
    "time contract": "86ZR",
    "call order": "86ZE",
    "invoice": "89",
    "invoice supplement": "89B",
    "price inquiry": "93",
    "quotation": "94",
    "purchase order": "96",
    "purchase order confirmation": "97",
}
EURO = gaeb.Currency(code="EUR", name="Euro")


@dataclass(frozen=True)
class Party:
    """Somebody who writes and reads files, with their own program."""

    short: str
    version: str
    address: gaeb.Address
    tax_number: str = ""

    @property
    def program(self) -> str:
        """The name of the program, which every file contains."""
        return f"{self.short} Office"

    def as_partner(self, award: str = "") -> gaeb.ContractParty:
        """The party in a contract, with the number of the award."""
        return gaeb.ContractParty(address=self.address, award_number=award or None)

    def as_issuer(self) -> gaeb.NamedAddress:
        """The party in an invoice or an order of articles."""
        return gaeb.NamedAddress(
            address=self.address, tax_number=self.tax_number or None
        )


def _party(
    short: str, version: str, name: str, street: str, tax_number: str = ""
) -> Party:
    address = gaeb.Address(
        name=name, street=street, postal_code="99999", city="Musterstadt"
    )
    return Party(short, version, address, tax_number)


INSTITUTE = _party("Institute", "3.4", "Institute for Building Costs", "Zahlenweg 7")
MAX = _party("Max", "3.4", "Max Mustermann", "Musterweg 5")
ARCHITECT = _party("Linden", "3.4", "Linden Architects", "Lindenallee 12")
HOLZER = _party(
    "Holzer", "3.3-2021", "Holzer Carpentry GmbH", "Sägewerkstr. 3", "99/111/00001"
)
SPENGLER = _party(
    "Spengler", "3.3-2021", "Spengler Sheet Metal GmbH", "Blechgasse 5", "99/111/00005"
)
KESSLER = _party("Kessler", "3.2", "Kessler Roofing GmbH", "Firstweg 21")
KLAR = _party("Klar", "3.3-2021", "Klar Windows GmbH", "Glasstr. 8", "99/111/00002")
SPAN = _party("Span", "3.1-2009", "Span Joinery", "Hobelgasse 2")
BRISE = _party(
    "Brise", "3.3-2021", "Brise Ventilation GmbH", "Windgasse 9", "99/111/00003"
)
KERN = _party("Kern", "3.2", "Kern Core Drilling GmbH", "Bohrweg 6")
# Brise leads the consortium with Kern.
CONSORTIUM = _party(
    "Brise", "3.3-2021", "Consortium Brise and Kern", "Windgasse 9", "99/111/00006"
)
PUTZ = _party("Putz", "3.3-2021", "Putz Facades GmbH", "Kellenweg 14", "99/111/00004")
NORD = _party("Nord", "3.1-2007", "Nord Building Supplies GmbH", "Hafenstr. 40")


@dataclass
class Exchange:
    """Sends files between the parties, and keeps for each party what it has.

    A party has a package for each work, such as the roof. It contains only the documents
    that this party has sent or received, and its folder contains their files.
    """

    folder: Path
    sent: list[gaeb.Document] = field(default_factory=list)
    packages: defaultdict[tuple[str, str], gaeb.WorkPackage] = field(
        default_factory=lambda: defaultdict(gaeb.WorkPackage)
    )

    def package(self, party: Party, work: str) -> gaeb.WorkPackage:
        """All documents that a party has about a work."""
        return self.packages[party.short, work]

    def documents(self, party: Party, work: str, kind: str) -> list[gaeb.Document]:
        """The documents of one kind that a party has about a work, oldest first."""
        return [it for it in self.package(party, work).documents if it.kind == kind]

    def send(
        self,
        document: gaeb.Document,
        sender: Party,
        recipient: Party,
        work: str,
        date: str,
        subject: str,
        *,
        damage: Callable[[bytes], bytes] = bytes,
    ) -> gaeb.Document:
        """Writes the document to a file and returns what the recipient reads from it.

        Max gives his architect a copy of every file that he sends or receives. The file has a version that the recipient can read. Nobody sends an incomplete
        file, so there must be nothing left to do. `damage` changes the file as another
        program with an error would write it.
        """
        creation = gaeb.Creation(
            date=date,
            time="12:00:00",
            software=sender.program,
            converter=sender.program,
        )
        original = document.__replace__(creation=creation)
        lost: tuple[gaeb.Notice, ...] = ()
        if recipient.version < document.version:
            document = document.__replace__(creation=gaeb.Creation())
            document, lost = document.convert(recipient.version)
        document = document.__replace__(creation=creation)
        if to_do := document.notices():
            lines = "\n".join(f"  {notice}" for notice in to_do)
            raise RuntimeError(f"{subject} is not complete:\n{lines}")

        phase = PHASES[document.kind]
        name = f"{len(self.sent) + 1:02}-{subject.lower().replace(' ', '-')}.x{phase}"
        xml = damage(document.to_xml())
        received = gaeb.Document.from_xml(xml)
        self.sent.append(received)
        copies = {sender.short: original, recipient.short: received}
        if MAX.short in copies:
            copies.setdefault(ARCHITECT.short, copies[MAX.short])
        for party, copy in copies.items():
            self.packages[party, work].add(copy)
            path = self.folder / party.lower() / work / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(xml)
        display.delivery(received, phase, date, sender.short, recipient.short, name)
        for notice in lost + received.notices():
            display.warning(str(notice))
        return received
