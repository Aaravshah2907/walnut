#!/usr/bin/env python3
"""Offline browser/API smoke tests using disposable data and loopback ports."""

from __future__ import annotations

import json
import os
import queue
import re
import shutil
import signal
import socket
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
STARTUP_TIMEOUT = 90
BROWSER_TIMEOUT = 30


def free_loopback_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return int(sock.getsockname()[1])


def local_opener() -> urllib.request.OpenerDirector:
    # Ignore proxy environment variables: every test request must stay on loopback.
    return urllib.request.build_opener(urllib.request.ProxyHandler({}))


def request(opener: urllib.request.OpenerDirector, url: str, payload=None):
    data = None if payload is None else json.dumps(payload).encode()
    req = urllib.request.Request(
        url,
        data=data,
        headers={"Content-Type": "application/json"} if data is not None else {},
    )
    try:
        with opener.open(req, timeout=3) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()


def wait_until_ready(process: subprocess.Popen, opener, api_port: int, web_port: int):
    deadline = time.monotonic() + STARTUP_TIMEOUT
    while time.monotonic() < deadline:
        if process.poll() is not None:
            raise RuntimeError(f"walnut web exited during startup (status {process.returncode})")
        try:
            api_status, _ = request(opener, f"http://127.0.0.1:{api_port}/healthz")
            web_status, _ = request(opener, f"http://127.0.0.1:{web_port}/")
            if api_status == 200 and web_status == 200:
                return
        except (OSError, urllib.error.URLError):
            pass
        time.sleep(0.25)
    raise TimeoutError("Walnut API/browser did not become ready before timeout")


def wait_for_link(log_path: Path, email: str, web_port: int, log_offset: int) -> str:
    pattern = re.compile(
        rf"http://127\.0\.0\.1:{web_port}/verify\?token=([a-f0-9]+)"
    )
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        text = log_path.read_bytes()[log_offset:].decode(errors="replace") if log_path.exists() else ""
        if email in text:
            match = pattern.search(text)
            if match:
                return match.group(1)
        time.sleep(0.1)
    raise TimeoutError("registration did not log a verification URL for the disposable account")


def find_chrome() -> str:
    configured = os.environ.get("CHROME_BIN")
    candidates = [configured] if configured else []
    for executable in ("google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "chrome"):
        found = shutil.which(executable)
        if found:
            candidates.append(found)
    if sys.platform == "darwin":
        candidates.append("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
    if os.name == "nt":
        for variable in ("PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"):
            base = os.environ.get(variable)
            if base:
                candidates.append(str(Path(base) / "Google/Chrome/Application/chrome.exe"))
    for candidate in candidates:
        if candidate and Path(candidate).is_file():
            return candidate
    raise FileNotFoundError("Chrome/Chromium not found; set CHROME_BIN to its executable")


def stop_process_tree(process: subprocess.Popen):
    if process.poll() is not None:
        return
    try:
        if os.name == "nt":
            subprocess.run(
                ["taskkill", "/PID", str(process.pid), "/T", "/F"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                check=False,
            )
        else:
            os.killpg(process.pid, signal.SIGTERM)
        process.wait(timeout=8)
    except (OSError, subprocess.TimeoutExpired):
        process.kill()
        process.wait(timeout=5)


def browser_dom(chrome: str, url: str, profile: Path) -> str:
    args = [
        chrome,
        "--headless=new",
        "--no-sandbox",
        "--disable-gpu",
        "--disable-dev-shm-usage",
        "--disable-background-networking",
        "--disable-extensions",
        "--no-first-run",
        "--no-proxy-server",
        "--host-resolver-rules=MAP * ~NOTFOUND,EXCLUDE 127.0.0.1,EXCLUDE localhost",
        f"--user-data-dir={profile}",
        "--virtual-time-budget=5000",
        "--dump-dom",
        url,
    ]
    options = {"stdout": subprocess.PIPE, "stderr": subprocess.DEVNULL}
    if os.name == "nt":
        options["creationflags"] = subprocess.CREATE_NEW_PROCESS_GROUP
    else:
        options["start_new_session"] = True
    process = subprocess.Popen(args, **options)
    chunks: queue.Queue[bytes | None] = queue.Queue()

    def read_output():
        try:
            while True:
                block = process.stdout.read1(65536)
                if not block:
                    break
                chunks.put(block)
        finally:
            chunks.put(None)

    reader = threading.Thread(target=read_output, daemon=True)
    reader.start()
    output = bytearray()
    deadline = time.monotonic() + BROWSER_TIMEOUT
    try:
        while time.monotonic() < deadline:
            try:
                block = chunks.get(timeout=0.25)
            except queue.Empty:
                if process.poll() is not None:
                    break
                continue
            if block is None:
                break
            output.extend(block)
            if b"</main>" in output:
                return output.decode(errors="replace")
        raise TimeoutError("Chrome did not render the Walnut page before timeout")
    finally:
        stop_process_tree(process)
        reader.join(timeout=2)


def assert_status_notice(dom: str, expected: str):
    match = re.search(r'<p role="status">(.*?)</p>', dom, flags=re.DOTALL)
    if not match or expected not in match.group(1):
        raise AssertionError(f"expected browser status notice {expected!r}")
    if "<h2>Log in</h2>" not in dom:
        raise AssertionError("verification should leave the browser on the login view")


def register(opener, web_port: int, email: str):
    status, body = request(
        opener,
        f"http://127.0.0.1:{web_port}/api/register",
        {"email": email, "password": "Temporary-e2e-password-42"},
    )
    if status != 201:
        raise AssertionError(f"registration returned HTTP {status}: {body.decode(errors='replace')}")


class CdpClient:
    """Minimal Chrome DevTools Protocol client over websocket-client."""

    def __init__(self, ws_url: str):
        import websocket

        self.ws = websocket.create_connection(ws_url, timeout=10)
        self.seq = 0

    def close(self):
        self.ws.close()

    def call(self, method: str, params: dict | None = None) -> dict:
        self.seq += 1
        call_id = self.seq
        self.ws.send(json.dumps({"id": call_id, "method": method, "params": params or {}}))
        while True:
            msg = json.loads(self.ws.recv())
            if msg.get("id") == call_id:
                if "error" in msg:
                    raise RuntimeError(f"CDP {method} failed: {msg['error']}")
                return msg.get("result", {})

    def eval(self, expression: str):
        res = self.call(
            "Runtime.evaluate",
            {"expression": expression, "returnByValue": True, "awaitPromise": True},
        )
        if "exceptionDetails" in res:
            raise RuntimeError(f"JS exception: {res['exceptionDetails']}")
        return res.get("result", {}).get("value")

    def wait_for(self, js_predicate: str, description: str, timeout: float = 12.0):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            if self.eval(f"Boolean({js_predicate})"):
                return
            time.sleep(0.15)
        raise AssertionError(f"timed out waiting for: {description}")

    def set_input(self, selector: str, value: str):
        self.eval(
            f"""(() => {{
                const el = document.querySelector({json.dumps(selector)});
                if (!el) throw new Error('missing element ' + {json.dumps(selector)});
                el.value = {json.dumps(value)};
                el.dispatchEvent(new Event('input', {{ bubbles: true }}));
                el.dispatchEvent(new Event('change', {{ bubbles: true }}));
            }})()"""
        )

    def press_enter(self):
        self.call(
            "Input.dispatchKeyEvent",
            {
                "type": "keyDown",
                "key": "Enter",
                "code": "Enter",
                "text": "\r",
                "unmodifiedText": "\r",
                "windowsVirtualKeyCode": 13,
                "nativeVirtualKeyCode": 13,
            },
        )
        self.call(
            "Input.dispatchKeyEvent",
            {
                "type": "keyUp",
                "key": "Enter",
                "code": "Enter",
                "windowsVirtualKeyCode": 13,
                "nativeVirtualKeyCode": 13,
            },
        )


def verify_interactive_workflows(chrome: str, address: str, email: str, password: str, profile: Path):
    cdp_port = free_loopback_port()
    args = [
        chrome,
        "--headless=new",
        "--no-sandbox",
        "--disable-gpu",
        "--disable-dev-shm-usage",
        "--disable-background-networking",
        "--disable-extensions",
        "--no-first-run",
        "--no-proxy-server",
        "--host-resolver-rules=MAP * ~NOTFOUND,EXCLUDE 127.0.0.1,EXCLUDE localhost",
        f"--user-data-dir={profile}",
        f"--remote-debugging-port={cdp_port}",
        "--remote-allow-origins=*",
        address,
    ]
    options = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}
    if os.name == "nt":
        options["creationflags"] = subprocess.CREATE_NEW_PROCESS_GROUP
    else:
        options["start_new_session"] = True
    process = subprocess.Popen(args, **options)
    opener = local_opener()
    cdp = None
    try:
        ws_url = None
        deadline = time.monotonic() + 15
        while time.monotonic() < deadline:
            try:
                status, raw = request(opener, f"http://127.0.0.1:{cdp_port}/json/list")
                if status == 200:
                    targets = json.loads(raw)
                    for target in targets:
                        if target.get("type") == "page" and target.get("webSocketDebuggerUrl"):
                            ws_url = target["webSocketDebuggerUrl"]
                            break
                    if ws_url:
                        break
            except (OSError, urllib.error.URLError, json.JSONDecodeError):
                pass
            time.sleep(0.15)
        if not ws_url:
            raise TimeoutError("Chrome remote debugging target did not appear")

        cdp = CdpClient(ws_url)
        cdp.call("Page.enable")
        cdp.call("Runtime.enable")

        # 1. Login and session restore across reload
        cdp.wait_for("document.querySelector('#login-email')", "login form")
        cdp.set_input("#login-email", email)
        cdp.set_input("#login-password", password)
        cdp.eval("document.querySelector('form button[type=\"submit\"]').click()")
        cdp.wait_for("document.querySelector('nav[aria-label=\"Primary\"]')", "authenticated app shell")

        cdp.call("Page.reload")
        cdp.wait_for("document.querySelector('nav[aria-label=\"Primary\"]')", "session restored after reload")

        # 2. Keyboard navigation to Transactions tab (4.5.5)
        cdp.call("Page.bringToFront")
        focused = cdp.eval(
            """(() => {
                const btn = [...document.querySelectorAll('nav[aria-label="Primary"] button')]
                    .find(b => b.textContent.trim() === 'Transactions');
                if (!btn) throw new Error('missing Transactions nav button');
                btn.focus();
                return document.activeElement === btn;
            })()"""
        )
        if not focused:
            raise AssertionError("Transactions nav button could not receive keyboard focus")
        cdp.press_enter()
        cdp.wait_for(
            """(() => {
                const btn = [...document.querySelectorAll('nav[aria-label="Primary"] button')]
                    .find(b => b.textContent.trim() === 'Transactions');
                return btn && btn.getAttribute('aria-current') === 'page' && document.querySelector('#tx-title');
            })()""",
            "Transactions section active via keyboard Enter",
        )

        # Verify every visible input/select in Transactions has an accessible label
        unlabeled = cdp.eval(
            """(() => {
                const els = [...document.querySelectorAll('input, select')].filter(e => e.offsetParent !== null);
                return els.filter(e => {
                    if (e.getAttribute('aria-label')) return false;
                    if (!e.id) return true;
                    return !document.querySelector('label[for="' + e.id + '"]');
                }).map(e => e.id || e.tagName);
            })()"""
        )
        if unlabeled:
            raise AssertionError(f"unlabeled form controls found: {unlabeled}")

        # 3. Create transaction validation error -> recovery -> form reset (4.4.5)
        cdp.set_input("#tx-title", "Morning Coffee")
        cdp.set_input("#tx-amount", "not-a-number")
        cdp.set_input("#tx-date", "2026-11-20")
        cdp.eval(
            """(() => {
                const form = document.querySelector('#tx-title').closest('form');
                form.querySelector('button[type="submit"]').click();
            })()"""
        )
        cdp.wait_for(
            "document.querySelector('p.error[role=\"alert\"]')?.textContent?.trim()?.length > 0",
            "validation alert after invalid amount",
        )
        if cdp.eval("document.querySelector('#tx-title').value") != "Morning Coffee":
            raise AssertionError("form unexpectedly cleared title after validation error")

        cdp.set_input("#tx-amount", "4.50")
        cdp.eval(
            """(() => {
                const form = document.querySelector('#tx-title').closest('form');
                form.querySelector('button[type="submit"]').click();
            })()"""
        )
        cdp.wait_for(
            "document.querySelector('p.status-notice[role=\"status\"]')?.textContent?.includes('Transaction created')",
            "transaction created status notice",
        )
        cdp.wait_for("document.body.innerText.includes('Morning Coffee')", "created transaction visible in list")
        if cdp.eval("document.querySelector('#tx-title').value") != "":
            raise AssertionError("tx-title was not reset after create")

        # 4. Edit transaction, cancel edit reset, then save edit (4.4.5)
        cdp.eval(
            """(() => {
                const row = [...document.querySelectorAll('tr, li')].find(r => r.textContent.includes('Morning Coffee'));
                const btn = [...row.querySelectorAll('button')].find(b => b.textContent.trim() === 'Edit');
                btn.click();
            })()"""
        )
        cdp.wait_for(
            "document.querySelector('#tx-title').value === 'Morning Coffee' && [...document.querySelectorAll('button')].some(b => b.textContent.trim() === 'Cancel edit')",
            "edit form populated",
        )
        cdp.eval("[...document.querySelectorAll('button')].find(b => b.textContent.trim() === 'Cancel edit').click()")
        cdp.wait_for(
            "![...document.querySelectorAll('button')].some(b => b.textContent.trim() === 'Cancel edit')",
            "cancel edit reset form state",
        )

        cdp.eval(
            """(() => {
                const row = [...document.querySelectorAll('tr, li')].find(r => r.textContent.includes('Morning Coffee'));
                const btn = [...row.querySelectorAll('button')].find(b => b.textContent.trim() === 'Edit');
                btn.click();
            })()"""
        )
        cdp.wait_for("document.querySelector('#tx-title').value === 'Morning Coffee'", "edit mode reopened")
        cdp.set_input("#tx-title", "Espresso")
        cdp.set_input("#tx-amount", "5.25")
        cdp.eval(
            """(() => {
                const form = document.querySelector('#tx-title').closest('form');
                form.querySelector('button[type="submit"]').click();
            })()"""
        )
        cdp.wait_for(
            "document.querySelector('p.status-notice[role=\"status\"]')?.textContent?.includes('Transaction updated')",
            "transaction updated status notice",
        )
        cdp.wait_for("document.body.innerText.includes('Espresso')", "updated transaction visible")

        # 5. Deletion confirmation dialog: cancel preserves, confirm deletes (4.5.4)
        cdp.eval(
            """(() => {
                const row = [...document.querySelectorAll('tr, li')].find(r => r.textContent.includes('Espresso'));
                const btn = [...row.querySelectorAll('button')].find(b => b.textContent.trim() === 'Delete');
                btn.click();
            })()"""
        )
        cdp.wait_for(
            "document.querySelector('[role=\"alertdialog\"][aria-label=\"Confirm transaction deletion\"]')",
            "delete confirmation alertdialog",
        )
        cdp.eval(
            """(() => {
                const dlg = document.querySelector('[role="alertdialog"][aria-label="Confirm transaction deletion"]');
                [...dlg.querySelectorAll('button')].find(b => b.textContent.trim() === 'Cancel').click();
            })()"""
        )
        cdp.wait_for(
            "!document.querySelector('[role=\"alertdialog\"][aria-label=\"Confirm transaction deletion\"]')",
            "delete dialog dismissed on Cancel",
        )
        if not cdp.eval("document.body.innerText.includes('Espresso')"):
            raise AssertionError("canceling delete removed the transaction")

        cdp.eval(
            """(() => {
                const row = [...document.querySelectorAll('tr, li')].find(r => r.textContent.includes('Espresso'));
                const btn = [...row.querySelectorAll('button')].find(b => b.textContent.trim() === 'Delete');
                btn.click();
            })()"""
        )
        cdp.wait_for(
            "document.querySelector('[role=\"alertdialog\"][aria-label=\"Confirm transaction deletion\"]')",
            "delete confirmation alertdialog reopened",
        )
        cdp.eval(
            """(() => {
                const dlg = document.querySelector('[role="alertdialog"][aria-label="Confirm transaction deletion"]');
                [...dlg.querySelectorAll('button')].find(b => b.textContent.trim() === 'Confirm delete').click();
            })()"""
        )
        cdp.wait_for(
            "document.querySelector('p.status-notice[role=\"status\"]')?.textContent?.includes('Transaction deleted')",
            "transaction deleted status notice",
        )
        cdp.wait_for("!document.body.innerText.includes('Espresso')", "deleted transaction removed from list")

        # 6. Theme persistence across reload (12.11)
        cdp.set_input("#appearance-theme", "nord")
        cdp.wait_for(
            "document.documentElement.getAttribute('data-theme') === 'nord' && localStorage.getItem('walnut-theme') === 'nord'",
            "nord theme applied and saved",
        )
        cdp.call("Page.reload")
        cdp.wait_for(
            "document.querySelector('nav[aria-label=\"Primary\"]') && document.documentElement.getAttribute('data-theme') === 'nord'",
            "theme persisted across reload",
        )

        # 7. Responsive layout check at mobile (375px) and desktop (1280px) across all 5 sections (12.1, 12.10, 12.12)
        for width, height, mobile in ((375, 812, True), (1280, 800, False)):
            cdp.call(
                "Emulation.setDeviceMetricsOverride",
                {"width": width, "height": height, "deviceScaleFactor": 1, "mobile": mobile},
            )
            for section in ("Dashboard", "Transactions", "Accounts", "Categories", "Settings"):
                cdp.eval(
                    f"""(() => {{
                        const btn = [...document.querySelectorAll('nav[aria-label="Primary"] button')]
                            .find(b => b.textContent.trim() === {json.dumps(section)});
                        if (!btn) throw new Error('missing nav tab ' + {json.dumps(section)});
                        btn.click();
                    }})()"""
                )
                cdp.wait_for(
                    f"[...document.querySelectorAll('nav[aria-label=\"Primary\"] button')].find(b => b.textContent.trim() === {json.dumps(section)})?.getAttribute('aria-current') === 'page'",
                    f"{section} active at {width}x{height}",
                )
                overflow = cdp.eval("document.documentElement.scrollWidth > window.innerWidth")
                if overflow:
                    scroll_w = cdp.eval("document.documentElement.scrollWidth")
                    inner_w = cdp.eval("window.innerWidth")
                    raise AssertionError(f"horizontal overflow on {section} at {width}x{height}: scrollWidth={scroll_w} > innerWidth={inner_w}")
    finally:
        if cdp is not None:
            try:
                cdp.close()
            except Exception:
                pass
        stop_process_tree(process)


def main() -> int:
    chrome = find_chrome()
    web_port = free_loopback_port()
    api_port = free_loopback_port()
    while api_port == web_port:
        api_port = free_loopback_port()

    opener = local_opener()
    with tempfile.TemporaryDirectory(prefix="walnut-web-e2e-") as temporary:
        data_dir = Path(temporary).resolve() / "data"
        project_data = (ROOT / "data").resolve()
        if data_dir == project_data or data_dir.is_relative_to(project_data):
            raise RuntimeError("test fixture unexpectedly resolved to the project's real data directory")
        data_dir.mkdir()
        log_path = Path(temporary) / "runner.log"
        env = os.environ.copy()
        env.update(
            WALNUT_DATA=str(data_dir),
            WALNUT_BASE_URL=f"http://127.0.0.1:{web_port}",
            WALNUT_ADDR=f"127.0.0.1:{api_port}",
            RUST_LOG="info",
            CARGO_NET_OFFLINE="true",
        )
        command = [
            "cargo", "run", "--offline", "-p", "walnut-tui", "--",
            "web", "--port", str(web_port), "--api-port", str(api_port),
        ]
        options = {"cwd": ROOT, "env": env, "stdout": log_path.open("w"), "stderr": subprocess.STDOUT}
        if os.name == "nt":
            options["creationflags"] = subprocess.CREATE_NEW_PROCESS_GROUP
        else:
            options["start_new_session"] = True
        runner = subprocess.Popen(command, **options)
        try:
            wait_until_ready(runner, opener, api_port, web_port)
            address = f"http://127.0.0.1:{web_port}"
            first_email = f"walnut-e2e-{os.getpid()}@example.invalid"
            first_log_offset = log_path.stat().st_size if log_path.exists() else 0
            register(opener, web_port, first_email)
            token = wait_for_link(log_path, first_email, web_port, first_log_offset)
            verify_url = f"{address}/verify?token={token}"

            success_dom = browser_dom(chrome, verify_url, Path(temporary) / "chrome-success")
            assert_status_notice(success_dom, "Email confirmed. You can log in now.")
            reused_dom = browser_dom(chrome, verify_url, Path(temporary) / "chrome-reuse")
            assert_status_notice(reused_dom, "This link is invalid or has expired")
            invalid_dom = browser_dom(
                chrome,
                f"{address}/verify?token=not-a-valid-token",
                Path(temporary) / "chrome-invalid",
            )
            assert_status_notice(invalid_dom, "This link is invalid or has expired")

            second_email = f"walnut-e2e-expired-{os.getpid()}@example.invalid"
            second_log_offset = log_path.stat().st_size
            register(opener, web_port, second_email)
            expired_token = wait_for_link(log_path, second_email, web_port, second_log_offset)
            with sqlite3.connect(data_dir / "auth.db", timeout=5) as database:
                cursor = database.execute(
                    "UPDATE tokens SET expires_at = 0 WHERE purpose = 'verify' "
                    "AND user_id = (SELECT id FROM users WHERE email = ?)",
                    (second_email,),
                )
                if cursor.rowcount != 1:
                    raise AssertionError("expected exactly one fresh verification token in isolated test data")
            expired_dom = browser_dom(
                chrome,
                f"{address}/verify?token={expired_token}",
                Path(temporary) / "chrome-expired",
            )
            assert_status_notice(expired_dom, "This link is invalid or has expired")

            verify_interactive_workflows(
                chrome,
                address,
                first_email,
                "Temporary-e2e-password-42",
                Path(temporary) / "chrome-interactive",
            )

            for endpoint in (f"http://127.0.0.1:{api_port}/healthz", address + "/"):
                status, _ = request(opener, endpoint)
                if status != 200:
                    raise AssertionError(f"service became unhealthy: {endpoint} returned {status}")
            logs = log_path.read_text(errors="replace")
            if "email verification completed successfully" not in logs:
                raise AssertionError("server did not log the successful verification event")
            if "email verification rejected: invalid or expired token" not in logs:
                raise AssertionError("server did not log the rejected verification event")
            print("PASS: ephemeral loopback ports, offline registration/verification UI, token reuse/expiry, interactive login/session/CRUD/delete/a11y workflows, health, and cleanup")
            return 0
        finally:
            stop_process_tree(runner)
            options["stdout"].close()


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except Exception as error:
        print(f"web e2e failed: {error}", file=sys.stderr)
        raise SystemExit(1)
