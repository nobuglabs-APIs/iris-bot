#!/usr/bin/env python3
"""End-to-end smoke test for the standalone Iris-Bot stack.

Runs against a stack started with `docker compose up --build`:

    python3 scripts/smoke.py

It creates a project through the Gateway, configures the offline mock provider,
sends a friction message, asks what to build next, and verifies that the Engine
returned at least one ranked decision. The created project is left in place so
it can be inspected in the console.
"""

from __future__ import annotations

import json
import os
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path
from urllib.parse import urlencode

ROOT = Path(__file__).resolve().parent.parent


def load_env() -> dict[str, str]:
    values: dict[str, str] = {}
    env_file = ROOT / ".env"
    if env_file.exists():
        for raw in env_file.read_text(encoding="utf-8").splitlines():
            line = raw.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, value = line.split("=", 1)
            values[key.strip()] = value.strip()
    return values


ENV = load_env()
GATEWAY = (
    os.environ.get("GATEWAY_PUBLIC_URL")
    or ENV.get("GATEWAY_PUBLIC_URL")
    or "http://localhost:8088"
).rstrip("/")
CONSOLE_ORIGIN = os.environ.get("IRIS_CONSOLE_ORIGIN") or (
    f"http://localhost:{ENV.get('CONSOLE_PORT', '8080')}"
)
ADMIN_TOKEN = os.environ.get("GATEWAY_ADMIN_TOKEN") or ENV.get(
    "GATEWAY_ADMIN_TOKEN", "dev-gateway-admin-token-change-me"
)


def request(
    method: str,
    path: str,
    body: dict | None = None,
    *,
    headers: dict[str, str] | None = None,
    origin: str | None = None,
    timeout: float = 120.0,
) -> dict:
    url = f"{GATEWAY}{path}"
    payload = None if body is None else json.dumps(body).encode()
    merged = {"Content-Type": "application/json"}
    if headers:
        merged.update(headers)
    if origin:
        merged["Origin"] = origin
    req = urllib.request.Request(url, data=payload, method=method, headers=merged)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as response:
            raw = response.read()
            return json.loads(raw) if raw else {}
    except urllib.error.HTTPError as error:
        detail = error.read().decode(errors="replace")
        raise RuntimeError(f"{method} {path} -> {error.code}: {detail}") from error
    except urllib.error.URLError as error:
        raise RuntimeError(f"{method} {path} -> {error.reason}") from error


def admin(method: str, path: str, body: dict | None = None) -> dict:
    return request(
        method,
        path,
        body,
        headers={"x-gateway-admin-token": ADMIN_TOKEN},
    )


def wait_for_gateway(seconds: int = 90) -> None:
    deadline = time.time() + seconds
    last_error = ""
    while time.time() < deadline:
        try:
            request("GET", "/health", timeout=5)
            return
        except RuntimeError as error:
            last_error = str(error)
            time.sleep(2)
    raise SystemExit(f"Gateway did not become healthy: {last_error}")


def main() -> int:
    wait_for_gateway()

    stamp = time.strftime("%Y-%m-%d %H:%M:%S")
    created = admin(
        "POST",
        "/v1/admin/projects",
        {
            "name": f"Smoke demo {stamp}",
            "allowed_origins": [CONSOLE_ORIGIN],
            "assistant_name": "Iris",
            "greeting": "Olá! Sou a Iris. Em que posso ajudar?",
        },
    )
    project = created["project"]
    project_id = project["id"]
    widget_key = project["widget_key"]
    print(f"✓ project created: {project_id} (engine {project['engine_project_id']})")

    admin(
        "PUT",
        f"/v1/admin/projects/{project_id}/llm",
        {"provider": "mock", "model": "mock-iris", "temperature": 0.4, "max_tokens": 800},
    )
    print("✓ mock LLM provider configured")

    widget_headers = {"Authorization": f"Bearer {widget_key}"}
    first = request(
        "POST",
        "/v1/chat",
        {
            "message": "The password reset button does nothing on mobile and I cannot log in.",
            "context": {"url": "http://localhost:8080/demo/", "title": "Forma demo"},
        },
        headers=widget_headers,
        origin=CONSOLE_ORIGIN,
    )
    conversation_id = first.get("conversation_id")
    if not first.get("reply") or not conversation_id:
        raise SystemExit(f"First chat turn failed: {first}")
    print(f"✓ first turn produced reply and conversation {conversation_id}")

    # The Engine processes queued signals in ~300 ms.
    time.sleep(2)

    second = request(
        "POST",
        "/v1/chat",
        {
            "message": "What should I build next?",
            "conversation_id": conversation_id,
            "context": {"url": "http://localhost:8080/demo/", "title": "Forma demo"},
        },
        headers=widget_headers,
        origin=CONSOLE_ORIGIN,
    )
    reply = second.get("reply", "")
    if not reply:
        raise SystemExit(f"Second chat turn produced no reply: {second}")
    print("✓ assistant reply to 'what should I build next?':")
    print("  " + reply.replace("\n", "\n  ")[:1200])

    decisions = admin("GET", f"/v1/admin/projects/{project_id}/decisions")
    items = decisions.get("data") or []
    if not items:
        raise SystemExit("No ranked decisions were produced by the Engine")
    top = items[0]
    action = (
        (top.get("recommendation") or {}).get("action")
        or (top.get("recommendation") or {}).get("title")
        or top.get("root_cause")
        or "unknown"
    )
    print(f"✓ {len(items)} ranked decision(s); top: {action}")

    demo_url = f"{CONSOLE_ORIGIN}/demo/?{urlencode({'apiUrl': GATEWAY, 'apiKey': widget_key})}"
    print("\nSmoke test passed. Inspect it in the console:")
    print(f"  Console: {CONSOLE_ORIGIN}")
    print(f"  Demo:    {demo_url}")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
    except RuntimeError as error:
        print(f"✗ {error}", file=sys.stderr)
        sys.exit(1)
