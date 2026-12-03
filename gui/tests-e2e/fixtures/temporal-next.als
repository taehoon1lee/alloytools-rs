-- E2E fixture (suite "temporal"): one configuration (a single Node), traces of up to 2 steps.
-- From the first answer, Java's A4Solution.fork gives: New Init 2 answers in all, New Config 1, New Trace 6.
sig Node {}
var sig On in Node {}
run { one Node } for 1 but 2 steps
