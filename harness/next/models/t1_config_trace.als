-- static configuration (succ) + a variable subset that follows it
sig Node { succ: lone Node }
var sig On in Node {}
fact { always On' in On + On.succ }
run {} for 2 but 1..3 steps
