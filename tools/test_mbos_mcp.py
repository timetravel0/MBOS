import unittest
from mbos_mcp import Bridge,process,catalog
class Fake:
    def call(self,name,args):
        if name!="mbos_context":raise ValueError("denied")
        return {"head":"fixture"}
class MCP(unittest.TestCase):
    def test_protocol(self):
        def req(m,p={}):return process({"jsonrpc":"2.0","id":1,"method":m,"params":p},Fake())
        self.assertEqual(req("initialize",{"protocolVersion":"2025-03-26"})["result"]["serverInfo"]["name"],"mbos")
        self.assertNotIn("mbos_import_commit",[t["name"] for t in catalog()])
        self.assertIn("fixture",req("tools/call",{"name":"mbos_context"})["result"]["content"][0]["text"])
        self.assertTrue(req("tools/call",{"name":"mbos_import_commit"})["result"]["isError"])
        self.assertIsNone(process({"jsonrpc":"2.0","method":"notifications/initialized"},Fake()))
        with self.assertRaises(ValueError):Bridge("https://example.com","x")
        with self.assertRaises(ValueError):Bridge("http://127.0.0.1:8080","x").call("mbos_context",{})
if __name__=="__main__":unittest.main()
