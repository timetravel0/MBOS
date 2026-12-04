"""Real browser acceptance against the host Rust server, no guest required."""
import pathlib, subprocess, tempfile, hashlib, json
from playwright.sync_api import sync_playwright, expect
ROOT=pathlib.Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    p=subprocess.Popen([str(ROOT/"target/debug/mbos"),str(pathlib.Path(tmp)/"db"),"serve","127.0.0.1:0"],stdout=subprocess.PIPE,text=True)
    try:
        ready=p.stdout.readline().split()
        assert ready[:3]==["MBOS","WEB","READY"],"Server not ready"
        with sync_playwright() as pw:
            browser=pw.chromium.launch()
            page=browser.new_page(viewport={"width":1280,"height":800})
            page.goto("http://"+ready[3])
            page.locator("#token").fill(ready[5])
            page.get_by_role("button",name="Connect",exact=True).click()
            expect(page.locator("#status")).to_have_text("Connected")
            page.once("dialog",lambda d:d.accept("budget"))
            page.locator("#newData").click()
            expect(page.locator("#title")).to_have_text("budget")
            page.get_by_role("button",name="+ Add field",exact=True).click()
            page.get_by_label("Field name").fill("amount")
            page.get_by_label("Field value").fill("50")
            page.get_by_role("button",name="Save revision").click()
            expect(page.locator("#status")).to_have_text("Saved")
            page.once("dialog",lambda d:d.accept("report"))
            page.locator("#newDoc").click()
            expect(page.locator("#title")).to_have_text("report")
            page.get_by_label("Document text").fill("Budget: ")
            page.get_by_label("Reference object").select_option("budget")
            expect(page.get_by_label("Reference field").locator("option")).to_have_text("amount")
            page.get_by_role("button",name="Insert reference").click()
            page.get_by_role("button",name="Save document").click()
            expect(page.locator("#rendered")).to_have_text("Budget: 50")
            page.get_by_role("button",name="budget · data r2",exact=True).click()
            expect(page.locator("#title")).to_have_text("budget")
            page.get_by_label("Field value").fill("60")
            page.get_by_role("button",name="Save revision").click()
            # Status was already "Saved" from the document; wait for the new revision instead.
            expect(page.locator("#intro")).to_have_text("data · revision 3")
            expect(page.locator("#status")).to_have_text("Saved")
            page.get_by_role("button",name="report · document r2",exact=True).click()
            expect(page.locator("#rendered")).to_have_text("Budget: 60")
            # Import an independent document through the review panel.
            head=json.loads(subprocess.check_output([str(ROOT/"target/debug/mbos"),str(pathlib.Path(tmp)/"db"),"head"])) 
            source="Budget report"
            plan={"contract":"mbos.semantic.v1","head":head,"source":source,"source_hash":hashlib.sha256(source.encode()).hexdigest(),"planner":"browser-fixture","unresolved":[],"document_id":"imported","document_expected":0,"template":"Budget report: {{budget:amount}}","operations":[]}
            page.locator("#semanticImport").click()
            page.locator("#planText").fill(json.dumps(plan))
            page.locator("#reviewPlan").click()
            expect(page.locator("#commitPlan")).to_be_enabled()
            page.once("dialog",lambda d:d.accept())
            page.locator("#commitPlan").click()
            expect(page.locator("#status")).to_have_text("Import committed")
            expect(page.locator("#rendered")).to_have_text("Budget report: 60")
            page.locator("#closeImport").click()
            page.set_viewport_size({"width":390,"height":844})
            assert page.evaluate("document.documentElement.scrollWidth <= window.innerWidth")
            page.locator("#verify").click()
            expect(page.locator("#status")).to_have_text("Journal verified")
            browser.close()
        print("MBOS BROWSER PASS")
    finally:
        p.terminate();p.wait(timeout=10)
