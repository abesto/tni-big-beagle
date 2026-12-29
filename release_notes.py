"""Print the Markdown for one Big Beagle release."""

import argparse
from datetime import date
from pathlib import Path
import re


def release_notes(text, tag):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise ValueError(f"Expected vMAJOR.MINOR.PATCH, got {tag!r}")

    key = f"[{tag[1:]}]"
    entries = []
    for section in re.split(r"^## +", text, flags=re.MULTILINE)[1:]:
        heading, _, body = section.partition("\n")
        if heading.startswith(key):
            entries.append((heading.strip(), body))

    if len(entries) != 1:
        raise ValueError(f"Expected one CHANGELOG.md entry for {tag}, found {len(entries)}")
    heading, body = entries[0]
    match = re.fullmatch(re.escape(key) + r" - ([0-9]{4}-[0-9]{2}-[0-9]{2})", heading)
    if not match:
        raise ValueError(f"Expected ## {key} - YYYY-MM-DD")
    date.fromisoformat(match[1])

    # The final release shares the end of the file with the comparison links.
    notes = re.split(r"^\[(?:Unreleased|[0-9]+\.[0-9]+\.[0-9]+)\]:", body,
                     maxsplit=1, flags=re.MULTILINE)[0].strip()
    if not any(line.strip() and not line.startswith("#") for line in notes.splitlines()):
        raise ValueError(f"Empty CHANGELOG.md entry for {tag}")
    return notes


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag")
    args = parser.parse_args()
    text = Path(__file__).with_name("CHANGELOG.md").read_text(encoding="utf-8")
    try:
        print(release_notes(text, args.tag))
    except ValueError as error:
        parser.error(str(error))
