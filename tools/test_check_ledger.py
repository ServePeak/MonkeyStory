#!/usr/bin/env python3
"""Regression test: a reachable proof row must not satisfy the gate."""

import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from check_ledger import load_unreachable_proof


class ProofGateTest(unittest.TestCase):
    def test_only_unreachable_rows_count(self):
        with tempfile.NamedTemporaryFile('w', delete=False, suffix='.tsv') as fh:
            fh.write('address\tverdict\tkind\n')
            fh.write('0x00401414\tunreachable\tunnamed\n')
            fh.write('0x004014b8\treachable\tunnamed\n')
            path = fh.name
        try:
            proof = load_unreachable_proof(path)
            self.assertIn('0x00401414', proof)
            self.assertNotIn('0x004014b8', proof)
        finally:
            os.unlink(path)


if __name__ == '__main__':
    unittest.main()
