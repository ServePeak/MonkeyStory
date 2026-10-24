# Variables the game reads that the port does not define

2 names. A missing variable is silent — the GML reads 0 and a condition on it is
quietly false, which is how `bbox_bottom` hid — so this list is the check that
there are no others.

| name | uses | example sites |
| --- | --- | --- |
| `No` | 1 | script 4 (Debug) |
| `fouthjob` | 1 | object 700 (MonkiMastr) 6/4 action_if_variable [params] |

A name that survives all of that is one the *game* does not define either, so
the runner reads 0 there too and the port matches it by reading 0: `No` is a
misspelling in the debug script, and `fouthjob` is read once and never set.
