-- past operators: the trace is unrolled (past depth > 1)
sig P {}
var sig Done in P {}
fact { no Done }
fact { always Done in Done' }
fact { always all p: Done | once p not in Done }
run { eventually Done = P } for 2 but 1..4 steps
