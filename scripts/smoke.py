#!/usr/bin/env python3
"""End-to-end smoke test for the standalone Iris-Bot stack.

Runs against a stack started with `docker compose up --build`:

    python3 scripts/smoke.py

It creates a project through the Gateway, configures the offline mock provider,
sends a friction message, asks what to build next, and verifies that the Engine
returned at least one ranked decision. It also exercises the extensibility
surface: custom HTTP tools, project knowledge and taxonomy, MCP discovery and
execution, tool approvals, chat rate limits, and the audit trail. The created
project is left in place so it can be inspected in the console.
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
LLM_GATEWAY = (
    os.environ.get("LLM_GATEWAY_URL")
    or ENV.get("LLM_GATEWAY_URL")
    or "http://localhost:8082"
).rstrip("/")
CONSOLE_ORIGIN = os.environ.get("IRIS_CONSOLE_ORIGIN") or (
    f"http://localhost:{ENV.get('CONSOLE_PORT', '8080')}"
)
ADMIN_TOKEN = os.environ.get("GATEWAY_ADMIN_TOKEN") or ENV.get(
    "GATEWAY_ADMIN_TOKEN", "dev-gateway-admin-token-change-me"
)
LLM_ADMIN_TOKEN = os.environ.get("LLM_ADMIN_TOKEN") or ENV.get(
    "LLM_ADMIN_TOKEN", "dev-llm-admin-token-change-me"
)
# Reachable from inside the Compose network. Override when running the smoke
# test against a deployment where the console has a different hostname.
TOOL_URL = os.environ.get("IRIS_SMOKE_TOOL_URL", "http://console/demo/tool.json")
MCP_URL = os.environ.get("IRIS_SMOKE_MCP_URL", "http://mcp-demo:8091/mcp")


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


def llm_request(
    method: str,
    path: str,
    body: dict | None = None,
    timeout: float = 120.0,
) -> dict:
    url = f"{LLM_GATEWAY}{path}"
    payload = None if body is None else json.dumps(body).encode()
    headers = {"Content-Type": "application/json", "x-llm-admin-token": LLM_ADMIN_TOKEN}
    req = urllib.request.Request(url, data=payload, method=method, headers=headers)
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

    created_tool = admin(
        "POST",
        f"/v1/admin/projects/{project_id}/tools",
        {
            "name": "lookup_order",
            "description": "Look up the demo order status and carrier.",
            "method": "GET",
            "url": TOOL_URL,
            "headers": {"Authorization": "Bearer smoke-secret"},
            "parameters": {"type": "object", "properties": {}, "required": []},
        },
    )
    tool_id = created_tool["tool"]["id"]
    listed = admin("GET", f"/v1/admin/projects/{project_id}/tools")
    listed_tools = listed.get("data") or []
    if not listed_tools or not listed_tools[0].get("has_headers"):
        raise SystemExit("Custom tool headers were not stored")
    if "smoke-secret" in json.dumps(listed_tools):
        raise SystemExit("Custom tool headers leaked in the admin response")
    print(f"✓ custom HTTP tool registered: {tool_id} (headers encrypted)")

    tool_turn = request(
        "POST",
        "/v1/chat",
        {
            "message": "Please use lookup_order to check order A-1042.",
            "conversation_id": conversation_id,
            "context": {"url": "http://localhost:8080/demo/", "title": "Forma demo"},
        },
        headers=widget_headers,
        origin=CONSOLE_ORIGIN,
    )
    tool_reply = tool_turn.get("reply", "")
    if "A-1042" not in tool_reply and "shipped" not in tool_reply:
        raise SystemExit(f"Assistant did not use the custom tool: {tool_turn}")
    print("✓ assistant called the project tool in a chat turn")

    tested = admin(
        "POST",
        f"/v1/admin/projects/{project_id}/tools/{tool_id}/test",
        {"arguments": {}},
    )
    result_body = ((tested.get("result") or {}).get("body")) or {}
    if not tested.get("ok") or (result_body.get("order") or {}).get("status") != "shipped":
        raise SystemExit(f"Custom tool execution failed: {tested}")
    print("✓ custom tool executed through the admin test endpoint")

    audit = admin("GET", f"/v1/admin/projects/{project_id}/audit?limit=20")
    events = audit.get("data") or []
    kinds = {
        event.get("kind")
        for event in events
        if event.get("tool_name") == "lookup_order" and event.get("ok")
    }
    if not {"tool_call", "tool_test"} <= kinds:
        raise SystemExit(f"Tool calls were not recorded in the audit trail: {events}")
    print("✓ chat and test tool calls recorded in the audit trail")

    # ── Knowledge and taxonomy ───────────────────────────────────────────
    created_knowledge = admin(
        "POST",
        f"/v1/admin/projects/{project_id}/knowledge",
        {
            "title": "Shipping policy",
            "content": "Orders ship in two business days and delivery is free above 50 EUR.",
        },
    )
    knowledge_id = created_knowledge["knowledge"]["id"]
    knowledge_list = admin("GET", f"/v1/admin/projects/{project_id}/knowledge")
    if not any(item.get("id") == knowledge_id for item in knowledge_list.get("data") or []):
        raise SystemExit("Knowledge entry was not stored")
    print("✓ project knowledge stored")

    updated = admin(
        "PATCH",
        f"/v1/admin/projects/{project_id}",
        {
            "taxonomy": [
                {
                    "name": "checkout",
                    "description": "Cart, payment, and order placement.",
                    "keywords": ["cart", "payment"],
                }
            ],
            "instructions": "Always answer in the language the visitor used.",
        },
    )
    project_view = updated.get("project") or {}
    if not project_view.get("taxonomy") or not project_view.get("instructions"):
        raise SystemExit(f"Taxonomy and instructions were not stored: {updated}")
    print("✓ project taxonomy and instructions stored")

    # ── MCP registration, discovery, execution, and approvals ───────────
    mcp_server = admin(
        "POST",
        f"/v1/admin/projects/{project_id}/mcp/servers",
        {"name": "demo", "url": MCP_URL},
    )
    server_view = mcp_server.get("server") or {}
    server_id = server_view.get("id")
    mcp_tools = server_view.get("tools") or []
    if not any(tool.get("name") == "search_orders" for tool in mcp_tools):
        raise SystemExit(f"MCP tools were not discovered: {mcp_server}")
    print(f"✓ MCP server registered and tools discovered: {len(mcp_tools)}")

    mcp_turn = request(
        "POST",
        "/v1/chat",
        {
            "message": 'Please use search_orders to find order "A-1042".',
            "conversation_id": conversation_id,
            "context": {"url": "http://localhost:8080/demo/", "title": "Forma demo"},
        },
        headers=widget_headers,
        origin=CONSOLE_ORIGIN,
    )
    mcp_reply = mcp_turn.get("reply", "")
    if "A-1042" not in mcp_reply:
        raise SystemExit(f"Assistant did not use the MCP tool: {mcp_turn}")
    print("✓ assistant called the MCP tool in a chat turn")

    write_tool = next((tool for tool in mcp_tools if tool.get("name") == "create_ticket"), None)
    if write_tool:
        admin(
            "PATCH",
            f"/v1/admin/projects/{project_id}/mcp/tools/{write_tool['id']}",
            {"requires_approval": True},
        )
        approval_turn = request(
            "POST",
            "/v1/chat",
            {
                "message": 'Please use create_ticket for order "A-1042" with summary "Damaged box".',
                "conversation_id": conversation_id,
                "context": {"url": "http://localhost:8080/demo/", "title": "Forma demo"},
            },
            headers=widget_headers,
            origin=CONSOLE_ORIGIN,
        )
        pending = admin("GET", f"/v1/admin/projects/{project_id}/approvals?limit=20")
        pending_items = [
            item
            for item in pending.get("data") or []
            if item.get("status") == "pending" and item.get("tool_name") == write_tool["qualified_name"]
        ]
        if not pending_items:
            raise SystemExit(f"Approval was not requested: {approval_turn}")
        approval_id = pending_items[0]["id"]
        admin(
            "POST",
            f"/v1/admin/projects/{project_id}/approvals/{approval_id}/approve",
        )
        decided = admin("GET", f"/v1/admin/projects/{project_id}/approvals?limit=20")
        approved = next(
            (item for item in decided.get("data") or [] if item.get("id") == approval_id), None
        )
        if not approved or approved.get("status") != "approved":
            raise SystemExit(f"Approval was not granted: {decided}")

        # The same call now runs, and the approval is consumed exactly once.
        approved_turn = request(
            "POST",
            "/v1/chat",
            {
                "message": 'Please use create_ticket for order "A-1042" with summary "Damaged box".',
                "conversation_id": conversation_id,
                "context": {"url": "http://localhost:8080/demo/", "title": "Forma demo"},
            },
            headers=widget_headers,
            origin=CONSOLE_ORIGIN,
        )
        if '"id": "T-' not in approved_turn.get("reply", ""):
            raise SystemExit(f"Approved tool call did not run: {approved_turn}")
        consumed = admin("GET", f"/v1/admin/projects/{project_id}/approvals?limit=20")
        if not any(
            item.get("id") == approval_id and item.get("status") == "consumed"
            for item in consumed.get("data") or []
        ):
            raise SystemExit(f"Approval was not consumed: {consumed}")
        print("✓ write tool call paused for approval, approved, executed, and consumed")

    # ── Chat rate limit ──────────────────────────────────────────────────
    admin(
        "PATCH",
        f"/v1/admin/projects/{project_id}",
        {"visitor_rate_limit_per_minute": 2, "chat_rate_limit_per_minute": 60},
    )
    rate_limited = False
    for _ in range(6):
        try:
            request(
                "POST",
                "/v1/chat",
                {
                    "message": "hello",
                    "conversation_id": conversation_id,
                    "visitor_id": "smoke-rate-limit-visitor",
                    "context": {"url": "http://localhost:8080/demo/", "title": "Forma demo"},
                },
                headers=widget_headers,
                origin=CONSOLE_ORIGIN,
            )
        except RuntimeError as error:
            if "429" in str(error) or "rate limit" in str(error).lower():
                rate_limited = True
                break
    if not rate_limited:
        raise SystemExit("Chat rate limit did not trigger")
    print("✓ chat rate limit enforced per visitor")

    # ── White-label branding ──────────────────────────────────────────────
    admin(
        "PATCH",
        f"/v1/admin/projects/{project_id}",
        {
            "brand_name": "Smoke Brand",
            "brand_primary_color": "#ff6b35",
            "brand_logo_url": "https://example.com/logo.svg",
            "brand_custom_css": ":root { --accent: #ff6b35; }",
        },
    )
    branding = admin("GET", f"/widget/branding/{project_id}")
    assert branding.get("name") == "Smoke Brand"
    assert branding.get("primaryColor") == "#ff6b35"
    assert branding.get("logoUrl") == "https://example.com/logo.svg"
    assert branding.get("customCss") == ":root { --accent: #ff6b35; }"
    print("✓ white-label branding configured and fetched")

    # Verify the snippet includes branding attributes
    snippet_resp = admin("GET", f"/v1/admin/projects/{project_id}/snippet")
    snippet = snippet_resp.get("snippet", "")
    assert 'data-brand-name="Smoke Brand"' in snippet
    assert 'data-brand-primary-color="#ff6b35"' in snippet
    assert 'data-brand-logo-url="https://example.com/logo.svg"' in snippet
    print("✓ widget snippet includes branding attributes")

    # ── Managed LLM plan ──────────────────────────────────────────────────
    plans = llm_request("GET", "/v1/admin/plans")
    plan_list = plans.get("data", [])
    starter = next((p for p in plan_list if p["id"] == "starter"), None)
    if not starter:
        raise SystemExit("Default 'starter' plan not found")
    print(f"✓ managed plan catalog available ({len(plan_list)} plans)")

    # Assign plan to project (standalone mode without managed provider)
    llm_request(
        "PUT",
        f"/v1/admin/projects/{project_id}/plan",
        {"plan_id": "starter"},
    )
    plan_assigned = llm_request("GET", f"/v1/admin/projects/{project_id}/plan")
    assert plan_assigned.get("assigned") is True
    assert plan_assigned.get("plan", {}).get("id") == "starter"
    print("✓ managed plan assigned to project")

    # Verify plan entitlements appear in usage endpoint
    usage = admin("GET", f"/v1/admin/projects/{project_id}/usage")
    plan_info = usage.get("plan")
    assert plan_info is not None and plan_info.get("plan_id") == "starter"
    print("✓ plan entitlements visible in usage endpoint")

    # ── Control-plane adapter: scoped grants ─────────────────────────────
    grant = admin(
        "POST",
        "/v1/admin/grants",
        {
            "project_id": project_id,
            "scopes": ["engine:signals:write", "engine:decisions:read"],
            "ttl_seconds": 3600,
        },
    )
    grant_token = grant.get("grant")
    if not grant_token:
        raise SystemExit(f"Grant was not issued: {grant}")
    assert grant.get("scopes") == ["engine:signals:write", "engine:decisions:read"]
    print("✓ scoped gateway grant issued")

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
