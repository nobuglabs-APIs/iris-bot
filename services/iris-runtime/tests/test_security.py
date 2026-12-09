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
        tampered = token[:-1] + ("A" if token[-1] != "A" else "B")
        with self.assertRaises(TokenError):
            verify_turn(tampered)

    def test_rejects_expired(self):
        token = sign_turn("project-a", "conversation-b", 1)
        # The token expires after one second; sleeping keeps the test simple and
        # deterministic enough for CI.
        time.sleep(2.1)
        with self.assertRaises(TokenError):
            verify_turn(token)


if __name__ == "__main__":
    unittest.main()
