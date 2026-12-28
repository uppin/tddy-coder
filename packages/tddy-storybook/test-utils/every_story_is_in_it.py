"""Every story file of the web packages is in the index of the built Storybook.

`STATIC` is the directory of the built Storybook and `STORY_FILES` the story files, by path in the
repository, separated by spaces (packages/tddy-storybook/BUILD.bazel).
"""

from __future__ import annotations

import json
import os
import posixpath
import unittest
from pathlib import Path

# The directory the paths of the index are relative to.
STORYBOOK = "packages/tddy-storybook"


class TheStaticStorybook(unittest.TestCase):
    def test_every_story_file_is_in_it(self):
        story_files = set(os.environ["STORY_FILES"].split())
        index = json.loads((Path(os.environ["STATIC"]) / "index.json").read_text())
        indexed = {
            posixpath.normpath(posixpath.join(STORYBOOK, entry["importPath"]))
            for entry in index["entries"].values()
        }

        self.assertTrue(story_files, "no story file is declared, so nothing was compared")
        self.assertEqual(
            sorted(story_files - indexed),
            [],
            "these story files are not in the built Storybook. A story lives in packages/tddy-storybook/src "
            "and is an input of //packages/tddy-storybook:static",
        )


if __name__ == "__main__":
    unittest.main()
