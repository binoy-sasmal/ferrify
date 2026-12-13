"""Offline regression tests for the strip-tags native log handoff parser."""

import json
from pathlib import Path
import unittest
from unittest.mock import Mock

import validate_native


TASK = {"task_id": "prepare-002", "role": "test-designer"}
NATIVE_ROLE = "ferrify-test-designer"
WORKER = {
    "task_id": TASK["task_id"],
    "role": NATIVE_ROLE,
    "ready": True,
    "summary": "The public fixtures request exact comparison.",
}


def codex_events(worker=None):
    if worker is None:
        worker = WORKER
    return [
        {"type": "thread.started", "thread_id": "codex-root"},
        {"type": "turn.started"},
        {
            "type": "item.completed",
            "item": {
                "type": "collab_tool_call",
                "tool": "spawn_agent",
                "status": "completed",
                "sender_thread_id": "codex-root",
                "receiver_thread_ids": ["codex-worker"],
            },
        },
        {
            "type": "item.completed",
            "item": {
                "type": "collab_tool_call",
                "tool": "wait",
                "status": "completed",
            },
        },
        {
            "type": "item.completed",
            "item": {
                "type": "agent_message",
                "phase": "final_answer",
                "text": f"```json\n{json.dumps(worker)}\n```",
            },
        },
        {"type": "turn.completed", "usage": {"output_tokens": 46}},
    ]


def claude_events(role=NATIVE_ROLE, is_error=False):
    return [
        {"type": "system", "subtype": "init", "session_id": "claude-root"},
        {
            "type": "user",
            "tool_use_result": {
                "status": "completed",
                "agentId": "claude-worker",
                "agentType": role,
                "content": [{"type": "text", "text": json.dumps(WORKER)}],
                "resolvedModel": "claude-haiku",
                "totalTokens": 81,
            },
        },
        {
            "type": "result",
            "subtype": "success",
            "is_error": is_error,
            "terminal_reason": "completed",
            "session_id": "claude-root",
        },
    ]


class NativeHandoffTests(unittest.TestCase):
    def load_events(self, arm, events):
        rows = "".join(json.dumps(event) + "\n" for event in events)
        log_bytes = rows.encode("utf-8-sig")
        log = Mock(spec=Path)
        log.read_text.side_effect = lambda *, encoding: log_bytes.decode(encoding)
        return validate_native.load_worker(arm, log, TASK)

    def test_codex_success_returns_receiver_and_terminal_usage(self):
        worker, trace = self.load_events("codex", codex_events())
        self.assertEqual(worker, WORKER)
        self.assertEqual(
            trace,
            {
                "execution_id": "codex-worker",
                "root_thread_id": "codex-root",
                "terminal": "turn.completed",
                "usage": {"output_tokens": 46},
                "role": NATIVE_ROLE,
            },
        )

    def test_codex_terminal_failure_rejects_spawn_and_ready_answer(self):
        events = codex_events()
        events[-1] = {"type": "turn.failed", "error": {"message": "usage limit exceeded"}}
        with self.assertRaisesRegex(ValueError, "Codex terminal event"):
            self.load_events("codex", events)

    def test_codex_rejects_duplicate_spawn(self):
        events = codex_events()
        events.insert(3, events[2])
        with self.assertRaisesRegex(ValueError, "expected one native Codex spawn, got 2"):
            self.load_events("codex", events)

    def test_codex_rejects_final_message_without_waiting(self):
        events = [event for event in codex_events() if event.get("item", {}).get("tool") != "wait"]
        with self.assertRaisesRegex(ValueError, "did not wait"):
            self.load_events("codex", events)

    def test_codex_rejects_wrong_task_or_role(self):
        for field, value in (("task_id", "prepare-003"), ("role", "ferrify-verifier")):
            with self.subTest(field=field):
                events = codex_events({**WORKER, field: value})
                with self.assertRaisesRegex(ValueError, "did not approve its assigned claim"):
                    self.load_events("codex", events)

    def test_codex_rejects_truthy_non_boolean_ready(self):
        for ready in (1, "true"):
            with self.subTest(ready=ready):
                events = codex_events({**WORKER, "ready": ready})
                with self.assertRaisesRegex(ValueError, "did not approve its assigned claim"):
                    self.load_events("codex", events)

    def test_claude_success_returns_exact_role_and_native_agent(self):
        worker, trace = self.load_events("claude", claude_events())
        self.assertEqual(worker, WORKER)
        self.assertEqual(
            trace,
            {
                "execution_id": "claude-worker",
                "role": NATIVE_ROLE,
                "root_thread_id": "claude-root",
                "terminal": "completed",
                "model": "claude-haiku",
                "tokens": 81,
            },
        )

    def test_claude_terminal_is_error_rejects_completed_worker(self):
        with self.assertRaisesRegex(ValueError, "Claude terminal event"):
            self.load_events("claude", claude_events(is_error=True))

    def test_claude_rejects_wrong_native_role_with_correct_payload(self):
        with self.assertRaisesRegex(ValueError, "wrong role"):
            self.load_events("claude", claude_events(role="ferrify-verifier"))

    def test_claude_rejects_duplicate_native_completion(self):
        events = claude_events()
        events.insert(2, events[1])
        with self.assertRaisesRegex(ValueError, "expected one Claude native completion, got 2"):
            self.load_events("claude", events)

    def test_native_task_artifact_can_be_nested_but_cannot_be_ambiguous(self):
        analysis = {"source_revision": "a" * 40}
        self.assertEqual(validate_native.native_artifact({"extra": {"analysis": analysis}}, "analyze"), analysis)
        with self.assertRaisesRegex(ValueError, "unambiguous analysis"):
            validate_native.native_artifact({"analysis": {}, "extra": {"analysis": analysis}}, "analyze")

    def test_native_review_may_return_flat_fields_alongside_claim_metadata(self):
        review = {"candidate_id": "a" * 64, "findings": []}
        flat = {**review, "task_id": "review-009", "ready": True}
        self.assertEqual(validate_native.native_artifact(flat, "review"), review)

    def test_native_pinned_revision_may_include_a_label_without_changing_identity(self):
        revision = "a" * 40
        actual = validate_native.canonical_identity({"source_revision": f"{revision} (upstream tag)"}, "source_revision", revision)
        self.assertEqual(actual, {"source_revision": revision})
        with self.assertRaisesRegex(ValueError, "claimed source_revision"):
            validate_native.canonical_identity({"source_revision": "b" * 40}, "source_revision", revision)

    def test_driver_binds_machine_identity_when_native_output_omits_it(self):
        revision = "a" * 40
        self.assertEqual(validate_native.canonical_identity({}, "source_revision", revision), {"source_revision": revision})


if __name__ == "__main__":
    unittest.main()
