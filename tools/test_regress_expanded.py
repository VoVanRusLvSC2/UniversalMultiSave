"""Exercise regression decisions without the SC2 toolchain."""
import unittest
import json
import tempfile
from pathlib import Path
from regress_expanded import audit, digest, verified_report


class ReportAudit(unittest.TestCase):
    def setUp(self):
        self.data = {
            "reference": {"fields": 4, "counts": {"Supported": 2, "Partial": 2}},
            "candidate": {"fields": 4, "counts": {"Supported": 4}},
            "transitions": {"resolved": 2},
        }

    def test_sparse_counts_and_exploratory_run(self):
        result = {}
        audit(result, self.data, True)
        self.assertEqual((result["resolved"], result["Partial"]), (2, 0))
        result = {}
        audit(result, self.data, False)
        self.assertNotIn("resolved", result)

    def test_hidden_regressions_even_with_lower_total(self):
        for key in ("additionalPartial", "downgraded", "missing"):
            with self.subTest(key=key):
                self.data["transitions"] = {"resolved": 2, key: 1}
                with self.assertRaisesRegex(ValueError, "Field regression"):
                    audit({}, self.data, True)

    def test_missing_transition(self):
        self.data["transitions"] = {}
        with self.assertRaisesRegex(ValueError, "transitions"):
            audit({}, self.data, True)

    def test_existing_reports_require_same_source_and_intact_verdicts(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp).resolve()
            case = folder / "1"
            case.mkdir()
            source = case / "Input.SC2Map"
            source.write_bytes(b"original")
            row = dict(ID="1", SHA256=digest(source))
            report = case / "report.tsv"
            report.write_bytes(b"report")
            record = dict(ID="1", Status="Verified", Report="1/report.tsv", SHA256=digest(report))
            (case / "case.json").write_text(json.dumps(record), encoding="utf-8")
            self.assertEqual(verified_report(folder, row), report)
            source.write_bytes(b"other")
            with self.assertRaisesRegex(ValueError, "Different source"):
                verified_report(folder, row)
            source.write_bytes(b"original")
            report.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "Report mismatch"):
                verified_report(folder, row)

    def test_unacceptable_verdict_even_without_baseline(self):
        for key in ("Blocked", "Unsupported", "Unstable", "Unknown"):
            self.data["candidate"]["counts"] = {"Supported": 3, key: 1}
            with self.assertRaisesRegex(ValueError, "Rejected field"):
                audit({}, self.data, False)


if __name__ == "__main__":
    unittest.main()
