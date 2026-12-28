import unittest

import make


class TitleTests(unittest.TestCase):
    def test_credits_override_milestones(self):
        for login in ("luciertanner", "leninworld", "AyhamJo7", "rjaysolamo", "brixtonpham", "fatihuzuntas"):
            self.assertEqual(make.contributor_tier(login.upper(), 100), "Core contributor")
        self.assertEqual(make.contributor_tier("bhesaniaaarish", 28), "Security contributor")
        self.assertEqual(make.contributor_tier("x7", 2), "Top contributor")

    def test_milestones_still_apply_to_other_people(self):
        self.assertEqual(make.contributor_tier(make.OWNER, 100), "Maintainer")
        for count, expected in [(0, "Contributor"), (10, "Core contributor"), (50, "Top contributor")]:
            self.assertEqual(make.contributor_tier("example", count), expected)
