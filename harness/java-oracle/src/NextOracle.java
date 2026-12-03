import java.io.File;
import java.util.ArrayList;
import java.util.List;

import edu.mit.csail.sdg.alloy4.A4Reporter;
import edu.mit.csail.sdg.alloy4.Err;
import edu.mit.csail.sdg.ast.Command;
import edu.mit.csail.sdg.parser.CompModule;
import edu.mit.csail.sdg.parser.CompUtil;
import edu.mit.csail.sdg.translator.A4Options;
import edu.mit.csail.sdg.translator.A4Solution;
import edu.mit.csail.sdg.translator.TranslateAlloyToKodkod;
import kodkod.engine.satlab.SATFactory;

/**
 * Oracle for the GUI's "next instance" operations (harness/check_next.py, harness/SCHEMA_NEXT.md).
 *
 * For one command, solves it afresh per operation and repeats that operation on the latest answer
 * (`A4Solution.fork(code)`, what VizGUI's buttons call) until UNSAT or `cap` answers (the first one counts):
 *   N = fork(-3) = next()   ("New", static commands)
 *   C = fork(-1)            ("New Config")
 *   P = fork(-2)            ("New Trace")
 *   I = fork(0)             ("New Init")
 *   F1 = fork(1), F2 = fork(2)  ("New Fork" while state 0 / 1 is shown)
 * Counts of a pure sequence do not depend on which later answers the SAT solver picks. C (every configuration) and
 * N (every instance) do not depend on the first answer either; P, I and F do (its configuration / prefix), so the
 * first answer is printed too ("first", AlloyOracle's instance format) and the judge compares them only when the
 * port's first answer is the same.
 *
 * Usage: java -cp alloy.jar;classes NextOracle --file F --cmd I --symmetry S --cap N --ops N,C,P,I,F1
 * Prints one JSON line: {"cmd":I,"symmetry":S,"status":"SAT|UNSAT|ERROR","temporal":b,"counts":{"C":n,...},
 * "errors":{"P":"msg",...}}
 */
public class NextOracle {

    public static void main(String[] args) throws Exception {
        String file = null, ops = "N";
        int cmdIdx = 0, symmetry = 20, cap = 10;
        for (int i = 0; i < args.length; i++) {
            switch (args[i]) {
                case "--file" :     file = args[++i]; break;
                case "--cmd" :      cmdIdx = Integer.parseInt(args[++i]); break;
                case "--symmetry" : symmetry = Integer.parseInt(args[++i]); break;
                case "--cap" :      cap = Integer.parseInt(args[++i]); break;
                case "--ops" :      ops = args[++i]; break;
                default :           throw new IllegalArgumentException(args[i]);
            }
        }
        StringBuilder out = new StringBuilder();
        out.append("{\"cmd\":").append(cmdIdx).append(",\"symmetry\":").append(symmetry);
        try {
            CompModule world = CompUtil.parseEverything_fromFile(A4Reporter.NOP, null, new File(file).getAbsolutePath());
            Command cmd = world.getAllCommands().get(cmdIdx);
            A4Solution first = solve(world, cmd, symmetry);
            boolean temporal = first.getMinTrace() != -1;
            out.append(",\"status\":\"").append(first.satisfiable() ? "SAT" : "UNSAT").append("\"");
            out.append(",\"temporal\":").append(temporal);
            if (first.satisfiable()) {
                // the first answer, as AlloyOracle prints it: P/I/F counts depend on it (C and N do not)
                AlloyOracle.Json j = new AlloyOracle.Json();
                AlloyOracle.instanceJson(j, first);
                out.append(",\"first\":").append(j.toString());
            }
            StringBuilder counts = new StringBuilder(), errors = new StringBuilder();
            for (String op : ops.split(",")) {
                if (!first.satisfiable())
                    break;
                int code = code(op);
                A4Solution s = solve(world, cmd, symmetry);
                int n = 1;
                try {
                    while (n < cap) {
                        A4Solution t = s.fork(code);
                        if (!t.satisfiable())
                            break;
                        n++;
                        s = t;
                    }
                    counts.append(counts.length() == 0 ? "" : ",").append("\"").append(op).append("\":").append(n);
                } catch (Throwable e) {
                    errors.append(errors.length() == 0 ? "" : ",").append("\"").append(op).append("\":\"").append(esc(e.getClass().getSimpleName() + ": " + e.getMessage())).append("\"");
                }
            }
            out.append(",\"counts\":{").append(counts).append("}");
            out.append(",\"errors\":{").append(errors).append("}");
        } catch (Err e) {
            out.append(",\"status\":\"ERROR\",\"error\":\"").append(esc(e.getMessage())).append("\"");
        }
        out.append("}");
        System.out.println(out);
        System.out.flush();
        System.exit(0);
    }

    static int code(String op) {
        switch (op) {
            case "N" :  return -3;
            case "C" :  return -1;
            case "P" :  return -2;
            case "I" :  return 0;
            default :
                if (op.startsWith("F"))
                    return Integer.parseInt(op.substring(1));
                throw new IllegalArgumentException(op);
        }
    }

    static A4Solution solve(CompModule world, Command cmd, int symmetry) throws Err {
        A4Options opt = new A4Options();
        opt.solver = SATFactory.get("sat4j");
        opt.symmetry = symmetry;
        return TranslateAlloyToKodkod.execute_command(A4Reporter.NOP, world.getAllReachableSigs(), cmd, opt);
    }

    static String esc(String s) {
        if (s == null)
            return "";
        StringBuilder b = new StringBuilder();
        for (char c : s.toCharArray()) {
            if (c == '"' || c == '\\')
                b.append('\\').append(c);
            else if (c == '\n')
                b.append("\\n");
            else if (c < 32)
                b.append(' ');
            else
                b.append(c);
        }
        return b.toString();
    }
}
