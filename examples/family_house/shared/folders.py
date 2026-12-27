"""How a party reads its documents, and how it sends one to another party."""

from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

import bimrails_gaeb as gaeb
from shared import display
from shared.contacts import Party

OUTPUT = Path(__file__).parents[1] / "output"

# The number that GAEB gives each kind of document. A file name ends with it.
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
class Folder:
    """The XML files that one party has about one job, such as the roof."""

    party: Party
    job: str

    @property
    def path(self) -> Path:
        """For example `output/klar/windows`."""
        return OUTPUT / self.party.short.lower() / self.job

    def package(self) -> gaeb.WorkPackage:
        """All documents, oldest first."""
        files = sorted(self.path.iterdir()) if self.path.exists() else []
        return gaeb.WorkPackage(
            [gaeb.Document.from_xml(file.read_bytes()) for file in files]
        )

    def documents(self, kind: str) -> list[gaeb.Document]:
        """The documents of one kind, oldest first."""
        return [it for it in self.package().documents if it.kind == kind]

    def last(self, kind: str) -> gaeb.Document:
        """The newest document of one kind."""
        return self.documents(kind)[-1]

    def send(
        self,
        document: gaeb.Document,
        recipient: Party,
        date: str,
        subject: str,
        *,
        damage: Callable[[bytes], bytes] = bytes,
    ) -> None:
        """Writes one file for the recipient, and one for this folder.

        The recipient gets the version that its program can read. `damage` puts an error into
        the files, as a faulty program would.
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
            # Without the creation, so that `lost` does not report that it was removed.
            blank = document.__replace__(creation=gaeb.Creation())
            sent, lost = blank.convert(recipient.version)
            sent = sent.__replace__(creation=creation)
        _check_complete(subject, own, sent)

        # The files of all parties are numbered in the order of the story.
        number = len({file.name for file in OUTPUT.glob("*/*/*")}) + 1
        phase = PHASES[document.kind]
        name = f"{number:02}-{subject.lower().replace(' ', '-')}.x{phase}"
        xml = damage(sent.to_xml())
        _write(self.path / name, damage(own.to_xml()))
        _write(Folder(recipient, self.job).path / name, xml)

        received = gaeb.Document.from_xml(xml)
        display.delivery(received, phase, self.party.short, recipient.short, name)
        display.notices([*lost, *received.notices()])


def folders_with(party: Party, kind: str) -> dict[str, Folder]:
    """The folders in which a party has a document of this kind, by the job."""
    files = OUTPUT.glob(f"{party.short.lower()}/*/*.x{PHASES[kind]}")
    return {job: Folder(party, job) for job in sorted({it.parent.name for it in files})}


def copy_new_files(owner: Party, other: Party) -> None:
    """Gives the other party each file that it does not have yet."""
    names = []
    for file in OUTPUT.glob(f"{owner.short.lower()}/*/*"):
        path = Folder(other, file.parent.name).path / file.name
        if not path.exists():
            _write(path, file.read_bytes())
            names.append(file.name)
    display.copies(sorted(names), owner.short, other.short)


def _check_complete(subject: str, *documents: gaeb.Document) -> None:
    """Nobody sends a document in which something is missing."""
    missing = [str(notice) for it in documents for notice in it.notices()]
    if missing:
        raise RuntimeError("\n  ".join([f"{subject} is not complete:", *missing]))


def _write(path: Path, xml: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(xml)
