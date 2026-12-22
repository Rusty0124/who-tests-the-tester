# TRACTOR public-corpus uninitialised-memory check

Corpus commit: 37960ee08a7c644ee66e29855eca33903f702e67

## Counts

- flagged and tagged: 5
- flagged and not tagged: 0
- tagged and not flagged: 42
- neither: 1087
- nondeterministic (A1!=A2 or B1!=B2): 34
- build failed (vectors): 0 in 0 cases
- stderr-only differences: 1
- un-tagged vectors whose expected output matches only one build: 0

## Flagged and not tagged

- none

Controls: [{"name": "toy_uninit", "a_stdout": "0 0", "b_stdout": "-1431655766 165", "flag": true}, {"name": "toy_clean", "a_stdout": "7 9", "b_stdout": "7 9", "flag": false}]

