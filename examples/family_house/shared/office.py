"""How a party reads its files, and how it sends files to others."""

from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

import bimrails_gaeb as gaeb
from shared import display
from shared.contacts import Party

OUTPUT = Path(__file__).parents[1] / "output"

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


@dataclass(frozen=True)
class Office:
    """The office of a party, with a folder for each work, such as the roof.

    It reads only the files in its own folder. Nothing stays in memory between two steps.
    """

    party: Party

    @property
    def folder(self) -> Path:
        """Where the files of the party are."""
        return OUTPUT / self.party.short.lower()

    def package(self, work: str) -> gaeb.WorkPackage:
        """All documents about a work, read from their files, oldest first."""
        files = sorted((self.folder / work).glob("*"))
        return gaeb.WorkPackage(
            [gaeb.Document.from_xml(file.read_bytes()) for file in files]
        )

    def documents(self, work: str, kind: str) -> list[gaeb.Document]:
        """The documents of one kind about a work, oldest first."""
        return [it for it in self.package(work).documents if it.kind == kind]

    def last(self, work: str, kind: str) -> gaeb.Document:
        """The newest document of a kind about a work."""
        return self.documents(work, kind)[-1]

    def works(self, kind: str) -> list[str]:
        """The works about which the party has a document of this kind."""
        files = self.folder.glob(f"*/*.x{PHASES[kind]}")
        return sorted({file.parent.name for file in files})

    def send(
        self,
        document: gaeb.Document,
        recipient: Party,
        work: str,
        date: str,
        subject: str,
        *,
        damage: Callable[[bytes], bytes] = bytes,
    ) -> None:
        """Writes the document to a file for the recipient, and to one for the own folder.

        The recipient gets a version that its program can read. Nobody sends an incomplete
        file, so there must be nothing left to do. `damage` changes the file as another
        program with an error would write it.
        """
        creation = gaeb.Creation(
            date=date,
            time="12:00:00",
            software=self.party.program,
            converter=self.party.program,
        )
        own = document.__replace__(creation=creation)
        sent, lost = own, ()
        if recipient.version < document.version:
            sent, lost = document.__replace__(creation=gaeb.Creation()).convert(
                recipient.version
            )
            sent = sent.__replace__(creation=creation)
        if to_do := [*own.notices(), *sent.notices()]:
            lines = "\n".join(f"  {notice}" for notice in to_do)
            raise RuntimeError(f"{subject} is not complete:\n{lines}")

        # The numbers go through the whole story.
        number = len({file.name for file in OUTPUT.glob("*/*/*")}) + 1
        phase = PHASES[document.kind]
        name = f"{number:02}-{subject.lower().replace(' ', '-')}.x{phase}"
        for office, copy in ((self, own), (Office(recipient), sent)):
            path = office.folder / work / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(damage(copy.to_xml()))

        received = gaeb.Document.from_xml(path.read_bytes())
        display.delivery(received, phase, date, self.party.short, recipient.short, name)
        for notice in (*lost, *received.notices()):
            display.warning(str(notice))

    def copy_to(self, other: Party) -> None:
        """Gives another party a copy of each file that it does not have yet."""
        names = []
        for file in sorted(self.folder.glob("*/*"), key=lambda it: it.name):
            path = Office(other).folder / file.relative_to(self.folder)
            if not path.exists():
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(file.read_bytes())
                names.append(file.name)
        display.copies(names, self.party.short, other.short)
