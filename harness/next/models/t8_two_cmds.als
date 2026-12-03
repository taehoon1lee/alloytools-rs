sig Proc { next: one Proc }
var sig Token in Proc {}
fact { one Token }
fact { always Token' = Token.next }
run {} for 2 but 1..4 steps
run { eventually Token != Token' } for 3 but 2..5 steps
