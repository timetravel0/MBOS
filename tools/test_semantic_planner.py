import unittest
from semantic_planner import finalize
class Planner(unittest.TestCase):
    def test_external_binding(self):
        p={"operations":[{"anchors":[{"path":"/x","quote":"é","start":2}]}],"unresolved":[]}
        r=finalize(p,"a é",{"sha256":"fixture"},"head","codex:test")
        self.assertEqual(r["operations"][0]["anchors"][0]["end"],4)
        self.assertEqual(r["head"],"head")
        self.assertEqual(r["planner"],"codex:test")
    def test_ambiguous(self):
        r=finalize({"operations":[{"anchors":[{"quote":"x"}]}],"unresolved":[]},"x x",{},"head","claude:test")
        self.assertTrue(r["unresolved"])
if __name__=="__main__":unittest.main()
