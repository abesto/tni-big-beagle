import unittest

from release_notes import release_notes


class ReleaseNotesTests(unittest.TestCase):
    def test_only_the_tagged_entry(self):
        text = """## [Unreleased]
- Draft
## [1.2.30] - 2026-05-01
- Unrelated
## [1.2.3] - 2026-04-01

### Added

- **Firewalls** → [details](https://example.org)

### Fixed

- Reloads
## [1.2.2] - 2026-03-01
- Older

[Unreleased]: https://example.org
[1.2.2]: https://example.org
"""
        self.assertEqual(release_notes(text, "v1.2.3"),
                         "### Added\n\n- **Firewalls** → [details](https://example.org)\n\n### Fixed\n\n- Reloads")
        self.assertEqual(release_notes(text, "v1.2.2"), "- Older")

    def test_reject_bad_entries(self):
        entry = "## [1.2.3] - 2026-04-01\n"
        for text in ("## [Unreleased]\n- Draft", entry, entry + "### Fixed\n",
                     entry * 2, "## [1.2.3]\n- No date", "## [1.2.3] - 2026-02-30\n- Invalid"):
            with self.subTest(text=text), self.assertRaises(ValueError):
                release_notes(text, "v1.2.3")
