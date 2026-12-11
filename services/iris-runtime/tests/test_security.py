import os
import unittest
import time

os.environ.setdefault("IRIS_INTERNAL_SIGNING_KEY", "test-signing-key-0123456789abcdef")

from app.security import TokenError, sign_turn, verify_turn  # noqa: E402


class SecurityTests(unittest.TestCase):
    def test_roundtrip(self):
        token = sign_turn("project-a", "conversation-b", 60)
        claims = verify_turn(token)
        self.assertEqual(claims["project_id"], "project-a")
        self.assertEqual(claims["conversation_id"], "conversation-b")

    def test_rejects_tampering(self):
        token = sign_turn("project-a", "conversation-b", 60)

        # Tamper with the payload. The signature is computed over the encoded
        # payload, so any change must invalidate it.
        payload, _, signature = token.partition(".")
        index = len(payload) // 2
        replacement = "B" if payload[index] == "A" else "A"
        tampered_payload = payload[:index] + replacement + payload[index + 1 :]
        with self.assertRaises(TokenError):
            verify_turn(f"{tampered_payload}.{signature}")

        # Tamper with the signature. The last base64 character only carries two
        # significant bits, so flipping it can decode to the same bytes; use a
        # character in the middle of the signature instead.
        index = len(signature) // 2
        replacement = "B" if signature[index] == "A" else "A"
        tampered_signature = signature[:index] + replacement + signature[index + 1 :]
        with self.assertRaises(TokenError):
            verify_turn(f"{payload}.{tampered_signature}")

    def test_rejects_expired(self):
        token = sign_turn("project-a", "conversation-b", 1)
        # The token expires after one second; sleeping keeps the test simple and
        # deterministic enough for CI.
        time.sleep(2.1)
        with self.assertRaises(TokenError):
            verify_turn(token)


if __name__ == "__main__":
    unittest.main()
