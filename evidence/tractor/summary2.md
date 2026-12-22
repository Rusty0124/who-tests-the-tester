# TRACTOR run 2

Corpus commit: 37960ee08a7c644ee66e29855eca33903f702e67

Old primary: {"flagged_and_tagged": 5, "flagged_not_tagged": 0, "tagged_not_flagged": 42, "neither": 1087}
New primary: {"flagged_and_tagged": 5, "flagged_not_tagged": 0, "tagged_not_flagged": 42, "neither": 1123}

Old aux: {"nondeterministic": 34, "build_failed": 0, "stderr_only": 1, "untagged_expected_one_build": 0}
New aux: {"nondeterministic": 35, "build_failed": 0, "stderr_only": 0, "untagged_expected_one_build": 0}

Totals: {"cases": 57, "vectors": 1205}

## Unstable (known, excluded from primary stop)
{"program": "B01_synthetic/009_stack_buffer_overflow", "vector": "/tmp/tractor-corpus/Public-Tests/B01_synthetic/009_stack_buffer_overflow/test_vectors/test09_overflow_int2.json", "old_bucket": "tagged_not_flagged", "new_bucket": "nondeterministic", "old": {"stderr_only": false, "match_a": true, "match_b": true}, "new": {"stderr_only": null, "match_a": null, "match_b": null}}
{"program": "B01_synthetic/015_return_stack_buffer", "vector": "/tmp/tractor-corpus/Public-Tests/B01_synthetic/015_return_stack_buffer/test_vectors/bad.json", "old_bucket": "nondeterministic", "new_bucket": "nondeterministic", "old": {"stderr_only": null, "match_a": null, "match_b": null}, "new": {"stderr_only": null, "match_a": null, "match_b": null}}
{"program": "B02_synthetic/strcpy", "vector": "/tmp/tractor-corpus/Public-Tests/B02_synthetic/strcpy/test_vectors/61.json", "old_bucket": "nondeterministic", "new_bucket": "nondeterministic", "old": {"stderr_only": null, "match_a": null, "match_b": null}, "new": {"stderr_only": null, "match_a": null, "match_b": null}}
