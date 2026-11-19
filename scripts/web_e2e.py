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

            for endpoint in (f"http://127.0.0.1:{api_port}/healthz", address + "/"):
                status, _ = request(opener, endpoint)
                if status != 200:
                    raise AssertionError(f"service became unhealthy: {endpoint} returned {status}")
            logs = log_path.read_text(errors="replace")
            if "email verification completed successfully" not in logs:
                raise AssertionError("server did not log the successful verification event")
            if "email verification rejected: invalid or expired token" not in logs:
                raise AssertionError("server did not log the rejected verification event")
            print("PASS: ephemeral loopback ports, offline registration/verification UI, token reuse/expiry, health, and cleanup")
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
