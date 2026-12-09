"""Short-lived turn token verification shared with the Rust services.

The runtime deliberately holds no provider keys, no database credentials, and no
Engine credentials. The only secret it needs is the internal signing key used to
verify a turn token issued by the gateway.
"""

from __future__ import annotations

import base64
import hashlib
import hmac
import json
import os
import time
from functools import lru_cache
from typing import Any


class TokenError(ValueError):
    pass


def _b64decode(value: str) -> bytes:
    padding = "=" * (-len(value) % 4)
    return base64.urlsafe_b64decode(value + padding)


def _secret() -> bytes:
    value = os.environ.get("IRIS_INTERNAL_SIGNING_KEY", "").strip()
    if len(value) < 16:
        raise RuntimeError("IRIS_INTERNAL_SIGNING_KEY must contain at least 16 bytes")
    return value.encode()


def verify_turn(token: str) -> dict[str, Any]:
    parts = token.split(".")
    if len(parts) != 2 or not parts[0] or not parts[1]:
        raise TokenError("invalid token shape")
    payload_b64, signature_b64 = parts
    expected = hmac.new(_secret(), payload_b64.encode(), hashlib.sha256).digest()
    supplied = _b64decode(signature_b64)
    if not hmac.compare_digest(expected, supplied):
        raise TokenError("signature mismatch")
    try:
        claims = json.loads(_b64decode(payload_b64))
    except (ValueError, json.JSONDecodeError) as error:
        raise TokenError("invalid payload") from error
    if claims.get("v") != 1:
        raise TokenError("unsupported token version")
    if not claims.get("project_id") or not claims.get("conversation_id"):
        raise TokenError("missing claims")
    if int(claims.get("exp", 0)) < int(time.time()):
        raise TokenError("token expired")
    return claims


def sign_turn(project_id: str, conversation_id: str, ttl_seconds: int = 120) -> str:
    """Only used by tests and local tooling; production tokens come from Rust."""
    payload = {
        "v": 1,
        "project_id": project_id,
        "conversation_id": conversation_id,
        "exp": int(time.time()) + max(1, ttl_seconds),
    }
    payload_b64 = base64.urlsafe_b64encode(
        json.dumps(payload, separators=(",", ":")).encode()
    ).rstrip(b"=").decode()
    signature = hmac.new(_secret(), payload_b64.encode(), hashlib.sha256).digest()
    signature_b64 = base64.urlsafe_b64encode(signature).rstrip(b"=").decode()
    return f"{payload_b64}.{signature_b64}"
