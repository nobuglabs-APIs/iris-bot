"""Stateless Iris turn runtime.

The runtime receives a turn envelope, calls the LLM Gateway with a short-lived
token, and returns the model message. It does not persist conversations, call
the Engine, or hold provider credentials.
"""

from __future__ import annotations

import os
from typing import Any

import httpx
from fastapi import FastAPI, Header, HTTPException
from pydantic import BaseModel, Field

from .security import TokenError, verify_turn

LLM_GATEWAY_URL = os.environ.get("LLM_GATEWAY_URL", "http://localhost:8082").rstrip("/")
TURN_TIMEOUT_SECONDS = float(os.environ.get("IRIS_TURN_TIMEOUT_SECONDS", "130"))

app = FastAPI(
    title="Iris-Bot Runtime",
    version="0.1.0",
    docs_url=None,
    redoc_url=None,
)


class ChatMessage(BaseModel):
    role: str = Field(min_length=1, max_length=32)
    content: str | None = Field(default=None, max_length=32_000)
    name: str | None = Field(default=None, max_length=128)
    tool_call_id: str | None = Field(default=None, max_length=128)
    tool_calls: list[dict[str, Any]] | None = None


class TurnRequest(BaseModel):
    messages: list[ChatMessage] = Field(min_length=1, max_length=200)
    system_prompt: str = Field(default="", max_length=16_000)
    tools: list[dict[str, Any]] = Field(default_factory=list, max_length=32)
    temperature: float | None = Field(default=None, ge=0.0, le=2.0)
    max_tokens: int | None = Field(default=None, ge=1, le=8_192)


@app.get("/health")
async def health() -> dict[str, str]:
    return {"status": "ok", "service": "iris-bot-runtime"}


@app.get("/health/live")
async def live() -> dict[str, str]:
    return {"status": "ok"}


@app.post("/v1/turn")
async def turn(
    payload: TurnRequest,
    authorization: str | None = Header(default=None),
) -> dict[str, Any]:
    token = _bearer(authorization)
    try:
        claims = verify_turn(token)
    except TokenError as error:
        raise HTTPException(status_code=401, detail=str(error)) from error

    messages = [message.model_dump(exclude_none=True) for message in payload.messages]
    if payload.system_prompt.strip():
        if not messages or messages[0].get("role") != "system":
            messages.insert(0, {"role": "system", "content": payload.system_prompt.strip()})

    body: dict[str, Any] = {
        "messages": messages,
        "tools": payload.tools,
    }
    if payload.temperature is not None:
        body["temperature"] = payload.temperature
    if payload.max_tokens is not None:
        body["max_tokens"] = payload.max_tokens

    headers = {
        "Authorization": f"Bearer {token}",
        "Content-Type": "application/json",
        "X-Iris-Project-Id": str(claims["project_id"]),
        "X-Iris-Conversation-Id": str(claims["conversation_id"]),
    }
    try:
        async with httpx.AsyncClient(timeout=TURN_TIMEOUT_SECONDS) as client:
            response = await client.post(
                f"{LLM_GATEWAY_URL}/v1/chat/completions",
                json=body,
                headers=headers,
            )
    except httpx.HTTPError as error:
        raise HTTPException(status_code=502, detail="LLM gateway unavailable") from error

    if response.status_code >= 400:
        detail = "LLM gateway rejected the turn"
        try:
            payload = response.json()
            detail = payload.get("error", {}).get("message", detail)
        except ValueError:
            pass
        raise HTTPException(status_code=502, detail=detail)

    data = response.json()
    choices = data.get("choices") or []
    if not choices:
        raise HTTPException(status_code=502, detail="LLM gateway returned no choices")
    message = choices[0].get("message") or {}
    return {
        "message": message,
        "usage": data.get("usage") or {},
        "iris": data.get("iris") or {},
    }


def _bearer(value: str | None) -> str:
    if not value or not value.startswith("Bearer "):
        raise HTTPException(status_code=401, detail="Missing turn token")
    token = value.removeprefix("Bearer ").strip()
    if not token:
        raise HTTPException(status_code=401, detail="Missing turn token")
    return token
