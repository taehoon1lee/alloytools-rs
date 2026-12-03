sig K { k: set K }
var sig M in K {}
fact { always M' = M.k }
run { some M } for 2 but 1..3 steps
