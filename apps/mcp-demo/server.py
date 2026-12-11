"""Minimal MCP server used by the standalone demo stack.

It speaks the Streamable HTTP transport of the Model Context Protocol over a
single POST endpoint: JSON-RPC 2.0 requests in, JSON-RPC responses out. It is
intentionally tiny — it exists so the Iris-Bot demo can exercise MCP tool
discovery, execution, and approval without depending on a third-party server.

Tools:
  - `search_orders`: search the demo catalog of orders
  - `create_ticket`: create a support ticket (marked as a write tool so the
    console can require approval before it runs)
"""

from __future__ import annotations

import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any

PROTOCOL_VERSION = "2024-11-05"
SESSION_ID = "iris-demo-mcp-session"

ORDERS = [
    {"id": "A-1042", "status": "shipped", "carrier": "Iris Express", "eta_days": 2},
    {"id": "A-1043", "status": "processing", "carrier": "Iris Express", "eta_days": 5},
    {"id": "A-1044", "status": "delivered", "carrier": "Iris Post", "eta_days": 0},
]

TOOLS = [
    {
        "name": "search_orders",
        "description": "Search demo orders by id or status and return the matching orders.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "query": {"type": "string", "description": "Order id or status fragment."},
                "limit": {"type": "integer", "minimum": 1, "maximum": 20},
            },
            "required": ["query"],
        },
    },
    {
        "name": "create_ticket",
        "description": "Create a support ticket for an order. This is a write operation.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "order_id": {"type": "string"},
                "summary": {"type": "string"},
            },
            "required": ["order_id", "summary"],
        },
    },
]

TICKETS: list[dict[str, Any]] = []


def tool_result(payload: Any) -> dict[str, Any]:
    return {
        "content": [{"type": "text", "text": json.dumps(payload, ensure_ascii=False)}],
        "isError": False,
    }


def call_tool(name: str, arguments: dict[str, Any]) -> dict[str, Any]:
    if name == "search_orders":
        query = str(arguments.get("query", "")).lower()
        limit = int(arguments.get("limit", 5) or 5)
        matches = [
            order
            for order in ORDERS
            if query in order["id"].lower() or query in order["status"].lower()
        ]
        return tool_result({"orders": matches[: max(1, min(limit, 20))], "total": len(matches)})
    if name == "create_ticket":
        order_id = str(arguments.get("order_id", ""))
        summary = str(arguments.get("summary", ""))
        if not order_id or not summary:
            return {
                "content": [{"type": "text", "text": "order_id and summary are required"}],
                "isError": True,
            }
        ticket = {
            "id": f"T-{len(TICKETS) + 1001}",
            "order_id": order_id,
            "summary": summary,
            "status": "open",
        }
        TICKETS.append(ticket)
        return tool_result({"ticket": ticket})
    return {
        "content": [{"type": "text", "text": f"unknown tool '{name}'"}],
        "isError": True,
    }


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server_version = "IrisDemoMCP/0.1"

    def log_message(self, fmt: str, *args: Any) -> None:  # noqa: A003 - stdlib signature
        if os.environ.get("MCP_VERBOSE"):
            super().log_message(fmt, *args)

    def _send_json(self, payload: Any, status: int = 200) -> None:
        body = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.send_header("mcp-session-id", SESSION_ID)
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:  # noqa: N802 - stdlib signature
        if self.path in ("/health", "/healthz"):
            self._send_json({"status": "ok", "service": "iris-demo-mcp"})
            return
        self._send_json({"error": "not found"}, status=404)

    def do_POST(self) -> None:  # noqa: N802 - stdlib signature
        if self.path not in ("/mcp", "/"):
            self._send_json({"error": "not found"}, status=404)
            return
        length = int(self.headers.get("content-length") or 0)
        raw = self.rfile.read(length) if length else b"{}"
        try:
            request = json.loads(raw or b"{}")
        except json.JSONDecodeError:
            self._send_json(
                {
                    "jsonrpc": "2.0",
                    "id": None,
                    "error": {"code": -32700, "message": "parse error"},
                },
                status=400,
            )
            return

        method = request.get("method")
        request_id = request.get("id")
        params = request.get("params") or {}

        if method == "initialize":
            self._send_json(
                {
                    "jsonrpc": "2.0",
                    "id": request_id,
                    "result": {
                        "protocolVersion": PROTOCOL_VERSION,
                        "capabilities": {"tools": {"listChanged": False}},
                        "serverInfo": {"name": "iris-demo-mcp", "version": "0.1.0"},
                    },
                }
            )
            return
        if method in ("notifications/initialized", "initialized"):
            self.send_response(202)
            self.send_header("content-length", "0")
            self.end_headers()
            return
        if method == "tools/list":
            self._send_json(
                {
                    "jsonrpc": "2.0",
                    "id": request_id,
                    "result": {"tools": TOOLS},
                }
            )
            return
        if method == "tools/call":
            name = str(params.get("name", ""))
            arguments = params.get("arguments") or {}
            self._send_json(
                {
                    "jsonrpc": "2.0",
                    "id": request_id,
                    "result": call_tool(name, arguments if isinstance(arguments, dict) else {}),
                }
            )
            return
        if method == "ping":
            self._send_json({"jsonrpc": "2.0", "id": request_id, "result": {}})
            return

        self._send_json(
            {
                "jsonrpc": "2.0",
                "id": request_id,
                "error": {"code": -32601, "message": f"method '{method}' not found"},
            },
            status=200,
        )


def main() -> None:
    host = os.environ.get("MCP_HOST", "0.0.0.0")
    port = int(os.environ.get("MCP_PORT", "8091"))
    server = ThreadingHTTPServer((host, port), Handler)
    server.serve_forever()


if __name__ == "__main__":
    main()
