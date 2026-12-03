sig A { var r: set A }
fact { always (r' = r or some r' - r) }
run { eventually some r } for 2 but 3 steps
