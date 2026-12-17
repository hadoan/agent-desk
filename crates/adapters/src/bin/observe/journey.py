"""Fixed, credential-free browser probe. Never accepts JavaScript or actions from the model."""
import json
import sys
from urllib.parse import urlsplit
from playwright.sync_api import sync_playwright, TimeoutError as BrowserTimeout

cfg = json.loads(sys.argv[1])
documents = {cfg["start"], cfg["destination"]}
hosts = {urlsplit(url).netloc for url in documents}


def filter_request(route):
    req = route.request
    url = urlsplit(req.url)
    # Intercept all writes, beacons, API access, unrelated frames and third parties.
    allowed = req.method == "GET" and url.scheme == "https" and url.netloc in hosts
    if (req.method == "GET" and req.resource_type == "stylesheet"
            and url.netloc == cfg["empty_stylesheet_host"] and url.netloc not in hosts):
        return route.fulfill(status=200, content_type="text/css", body="")
    if allowed and ((req.resource_type == "document" and req.url in documents)
                    or req.resource_type in {"script", "stylesheet", "font", "image"}):
        response = route.fetch(max_redirects=0, timeout=3500)
        if response.status == 200:
            return route.fulfill(response=response)
    route.abort()


def check(browser):
    context = browser.new_context(
        viewport={"width": cfg["width"], "height": cfg["height"]},
        locale="en-US", service_workers="block", accept_downloads=False,
        extra_http_headers={"DNT": "1", "Sec-GPC": "1"})
    context.route("**/*", filter_request)
    context.route_web_socket("**/*", lambda socket: socket.close())
    page = context.new_page()
    page.set_default_timeout(2200)
    response = page.goto(cfg["start"], wait_until="domcontentloaded")
    if not response or response.status != 200:
        return False
    if cfg["reveal"]:
        page.locator(cfg["reveal"]).first.click()
    link = page.locator(cfg["link"]).first
    link.wait_for(state="visible")
    if link.evaluate("node => node.href") != cfg["destination"]:
        return False
    link.click()
    page.wait_for_url(cfg["destination"], wait_until="domcontentloaded")
    page.locator(cfg["visible"]).first.wait_for(state="visible")
    return page.url == cfg["destination"]


with sync_playwright() as runtime:
    browser = runtime.chromium.launch(
        executable_path=cfg["browser"], headless=True, chromium_sandbox=True, timeout=3000)
    try:
        print(int(check(browser)))
    except BrowserTimeout:
        print(0)
    finally:
        browser.close()
