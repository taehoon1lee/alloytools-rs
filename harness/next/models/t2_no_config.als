-- no static freedom (one sigs only): "New Config" has nothing to change
abstract sig Color {}
one sig Red, Green extends Color {}
one sig Light { var color: one Color }
fact { always Light.color' != Light.color }
run {} for 3 but 1..4 steps
