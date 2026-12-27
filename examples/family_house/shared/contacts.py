"""The address book: who takes part, and which GAEB version their program uses."""

from dataclasses import dataclass

import bimrails_gaeb as gaeb


@dataclass(frozen=True)
class Party:
    """Somebody who sends and receives files."""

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
        """The party that sends an invoice, with its tax number."""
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
LINDEN = _party("Linden", "3.4", "Linden Architects", "Lindenallee 12")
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
# Brise and Kern together. The files are in the folder of Brise, who leads it.
CONSORTIUM = _party(
    "Brise", "3.3-2021", "Consortium Brise and Kern", "Windgasse 9", "99/111/00006"
)
PUTZ = _party("Putz", "3.3-2021", "Putz Facades GmbH", "Kellenweg 14", "99/111/00004")
NORD = _party("Nord", "3.1-2007", "Nord Building Supplies GmbH", "Hafenstr. 40")
