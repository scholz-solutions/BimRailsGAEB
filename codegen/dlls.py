"""Print the DLL names a Windows module mentions, one per line.

Usage: dlls.py MODULE. The import table of a module names every DLL it
loads, so a library that is linked statically has no name here.
"""

import re
import sys
from pathlib import Path


def main() -> None:
    data = Path(sys.argv[1]).read_bytes()
    names = {
        m.decode().lower() for m in re.findall(rb"[\w.+-]+\.dll", data, re.IGNORECASE)
    }
    print(*sorted(names), sep="\n")


if __name__ == "__main__":
    main()
