import java.awt.Color;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.geom.CubicCurve2D;
import java.awt.geom.Rectangle2D;
import java.awt.image.BufferedImage;
import java.io.BufferedReader;
import java.io.File;
import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.InputStreamReader;
import java.io.PrintStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import edu.mit.csail.sdg.alloy4.A4Reporter;
import edu.mit.csail.sdg.alloy4.Pair;
import edu.mit.csail.sdg.alloy4graph.Artist;
import edu.mit.csail.sdg.alloy4graph.Graph;
import edu.mit.csail.sdg.alloy4graph.GraphEdge;
import edu.mit.csail.sdg.alloy4graph.GraphNode;
import edu.mit.csail.sdg.alloy4viz.AlloyAtom;
import edu.mit.csail.sdg.alloy4viz.AlloyInstance;
import edu.mit.csail.sdg.alloy4viz.AlloyModel;
import edu.mit.csail.sdg.alloy4viz.AlloyProjection;
import edu.mit.csail.sdg.alloy4viz.AlloyRelation;
import edu.mit.csail.sdg.alloy4viz.AlloySet;
import edu.mit.csail.sdg.alloy4viz.AlloyTuple;
import edu.mit.csail.sdg.alloy4viz.AlloyType;
import edu.mit.csail.sdg.alloy4viz.StaticGraphMaker;
import edu.mit.csail.sdg.alloy4viz.StaticInstanceReader;
import edu.mit.csail.sdg.alloy4viz.StaticProjector;
import edu.mit.csail.sdg.alloy4viz.VizState;
import edu.mit.csail.sdg.ast.Command;
import edu.mit.csail.sdg.parser.CompModule;
import edu.mit.csail.sdg.parser.CompUtil;
import edu.mit.csail.sdg.translator.A4Options;
import edu.mit.csail.sdg.translator.A4Solution;
import edu.mit.csail.sdg.translator.TranslateAlloyToKodkod;
import kodkod.engine.satlab.SATFactory;

/**
 * Java oracle for the GUI (visualizer) harness. See harness/SCHEMA_VIZ.md.
 *
 * <p>
 * Replays what Alloy 6.2.0's visualizer does when it shows an instance (VizGUI.loadXML ->
 * VizState -> VizGraphPanel.remakeAll -> StaticGraphMaker.produceGraph -> GraphViewer ->
 * Graph.layout), but without Swing panels, and dumps three levels as JSON:
 * <ol>
 * <li>model : the (projected) AlloyModel/AlloyInstance the theme sees</li>
 * <li>graph : nodes/edges/legends produced by StaticGraphMaker (before layout)</li>
 * <li>layout: coordinates after Graph.layout() + the DOT export text</li>
 * </ol>
 * Font metrics are replaced by a fixed synthetic metric (see FakeMetrics) so the layout is
 * independent of installed fonts and of the OS; the Rust port must use the same metric in
 * harness mode.
 *
 * <pre>
 * java -cp "dist.jar;classes" VizOracle --batch            (stdin: case\txml\tstate\ttheme\tproject)
 * java -cp "dist.jar;classes" VizOracle [--json] --case ID --xml F [--state N] [--theme T] [--project A,B]
 * java -cp "dist.jar;classes" VizOracle --dump-xml         (stdin: als\tcmdIndex\toutXml)
 * </pre>
 *
 * theme = default | magic | thm:&lt;path&gt; ; project = "-" or comma-separated type names.
 */
public class VizOracle {

    static final String TOOL = "java-alloy-6.2.0";
    static PrintStream  out;

    // ------------------------------------------------------------------ synthetic font metrics

    static final int ASCENT  = 12;
    static final int DESCENT = 4;

    /** Width of one UTF-16 code unit: plain = 6 + (c % 5), bold = plain + 1. */
    static int textWidth(String s, boolean bold) {
        int w = 0;
        for (int i = 0; i < s.length(); i++)
            w += 6 + (s.charAt(i) % 5) + (bold ? 1 : 0);
        return w;
    }

    static final class FakeMetrics extends FontMetrics {

        private static final long serialVersionUID = 1L;
        final boolean             bold;

        FakeMetrics(Font f, boolean bold) {
            super(f);
            this.bold = bold;
        }

        @Override
        public int getAscent() {
            return ASCENT;
        }

        @Override
        public int getDescent() {
            return DESCENT;
        }

        @Override
        public int getLeading() {
            return 0;
        }

        @Override
        public int getMaxAscent() {
            return ASCENT;
        }

        @Override
        public int getMaxDescent() {
            return DESCENT;
        }

        @Override
        public int stringWidth(String s) {
            return textWidth(s, bold);
        }

        @Override
        public int charWidth(char c) {
            return textWidth(String.valueOf(c), bold);
        }

        @Override
        public Rectangle2D getStringBounds(String s, Graphics g) {
            return new Rectangle2D.Double(0, -ASCENT, textWidth(s, bold), ASCENT + DESCENT);
        }
    }

    /** Pre-fills Artist's private static font cache so Artist.calc() never touches real fonts. */
    static void installFakeMetrics() throws Exception {
        BufferedImage img = new BufferedImage(1, 1, BufferedImage.TYPE_INT_RGB);
        Graphics2D g = (Graphics2D) img.getGraphics();
        Font plain = new Font(Font.SANS_SERIF, Font.PLAIN, 12);
        Font bold = new Font(Font.SANS_SERIF, Font.BOLD, 12);
        g.setFont(plain);
        setStatic(Artist.class, "cachedGraphics", g);
        setStatic(Artist.class, "cachedPlainFont", plain);
        setStatic(Artist.class, "cachedBoldFont", bold);
        setStatic(Artist.class, "cachedPlainMetrics", new FakeMetrics(plain, false));
        setStatic(Artist.class, "cachedBoldMetrics", new FakeMetrics(bold, true));
        setStatic(Artist.class, "cachedMaxAscent", ASCENT);
        setStatic(Artist.class, "cachedMaxDescent", DESCENT);
        if (Artist.getMaxAscentAndDescent() != ASCENT + DESCENT)
            throw new IllegalStateException("fake font metrics were not installed");
    }

    // ------------------------------------------------------------------ reflection helpers

    static final Map<String,Field> FIELDS = new HashMap<>();

    static Field field(Class< ? > c0, String name) {
        String key = c0.getName() + "#" + name;
        Field f = FIELDS.get(key);
        if (f != null)
            return f;
        for (Class< ? > c = c0; c != null; c = c.getSuperclass()) {
            try {
                f = c.getDeclaredField(name);
                f.setAccessible(true);
                FIELDS.put(key, f);
                return f;
            } catch (NoSuchFieldException e) {
                // try the superclass
            }
        }
        throw new IllegalStateException("no field " + name + " in " + c0.getName());
    }

    static Object get(Object o, String name) {
        try {
            return field(o.getClass(), name).get(o);
        } catch (IllegalAccessException e) {
            throw new IllegalStateException(e);
        }
    }

    static int getInt(Object o, String name) {
        return ((Number) get(o, name)).intValue();
    }

    static void setStatic(Class< ? > c, String name, Object v) throws Exception {
        field(c, name).set(null, v);
    }

    static Object callStatic(Class< ? > c, String name, Class< ? >[] types, Object... args) throws Throwable {
        Method m = c.getDeclaredMethod(name, types);
        m.setAccessible(true);
        try {
            return m.invoke(null, args);
        } catch (InvocationTargetException e) {
            throw e.getCause();
        }
    }

    // ------------------------------------------------------------------ JSON

    static String quote(String s) {
        StringBuilder b = new StringBuilder("\"");
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            switch (c) {
                case '"' :
                    b.append("\\\"");
                    break;
                case '\\' :
                    b.append("\\\\");
                    break;
                case '\n' :
                    b.append("\\n");
                    break;
                case '\r' :
                    b.append("\\r");
                    break;
                case '\t' :
                    b.append("\\t");
                    break;
                default :
                    if (c < 0x20)
                        b.append(String.format("\\u%04x", (int) c));
                    else
                        b.append(c);
            }
        }
        return b.append('"').toString();
    }

    @SuppressWarnings("unchecked" )
    static void json(StringBuilder sb, Object v) {
        if (v == null) {
            sb.append("null");
        } else if (v instanceof String) {
            sb.append(quote((String) v));
        } else if (v instanceof Boolean || v instanceof Integer || v instanceof Long) {
            sb.append(v);
        } else if (v instanceof Double || v instanceof Float) {
            double d = ((Number) v).doubleValue();
            if (Double.isNaN(d) || Double.isInfinite(d))
                sb.append(quote(Double.toString(d)));
            else if (d == Math.rint(d) && Math.abs(d) < 1e15)
                sb.append((long) d).append(".0");
            else
                sb.append(Double.toString(d));
        } else if (v instanceof Map) {
            sb.append('{');
            boolean first = true;
            for (Map.Entry<String,Object> e : ((Map<String,Object>) v).entrySet()) {
                if (!first)
                    sb.append(',');
                first = false;
                sb.append(quote(e.getKey())).append(':');
                json(sb, e.getValue());
            }
            sb.append('}');
        } else if (v instanceof List) {
            sb.append('[');
            boolean first = true;
            for (Object x : (List<Object>) v) {
                if (!first)
                    sb.append(',');
                first = false;
                json(sb, x);
            }
            sb.append(']');
        } else {
            throw new IllegalArgumentException("not JSON: " + v.getClass());
        }
    }

    static Map<String,Object> obj() {
        return new LinkedHashMap<>();
    }

    static String hex(Color c) {
        return c == null ? null : String.format("#%06x", c.getRGB() & 0xFFFFFF);
    }

    static String enumName(Object e) {
        return e == null ? null : ((Enum< ? >) e).name();
    }

    // ------------------------------------------------------------------ the visualizer replay

    /** Applies the theme exactly as the GUI would (fresh VizState = default theme). */
    static VizState makeState(AlloyInstance inst, String theme) throws Exception {
        VizState vs = new VizState(inst);
        if (theme.equals("default")) {
            // VizGUI.loadXML: new VizState(instance) -> resetTheme()
        } else if (theme.equals("magic")) {
            // VizGUI.doMagicLayout
            vs.resetTheme();
            try {
                // MagicLayout / MagicColor are package-private
                callStatic(Class.forName("edu.mit.csail.sdg.alloy4viz.MagicLayout"), "magic", new Class< ? >[] {
                                                                                                         VizState.class
                }, vs);
                callStatic(Class.forName("edu.mit.csail.sdg.alloy4viz.MagicColor"), "magic", new Class< ? >[] {
                                                                                                        VizState.class
                }, vs);
            } catch (Throwable ex) {
                // the GUI swallows errors here as well
            }
        } else if (theme.startsWith("thm:")) {
            // VizGUI "Load Theme" -> VizState.loadPaletteXML
            vs.loadPaletteXML(theme.substring(4));
        } else {
            throw new IllegalArgumentException("unknown theme " + theme);
        }
        return vs;
    }

    /** VizGraphPanel.remakeAll: each projected type -> first atom of the sorted atom list. */
    static AlloyProjection makeProjection(VizState vs) {
        Map<AlloyType,AlloyAtom> map = new LinkedHashMap<>();
        for (AlloyType t : vs.getProjectedTypes()) {
            List<AlloyAtom> atoms = new ArrayList<>(vs.getOriginalInstance().type2atoms(t));
            Collections.sort(atoms);
            map.put(t, atoms.isEmpty() ? null : atoms.get(0));
        }
        return new AlloyProjection(map);
    }

    static String setKey(AlloySet s) {
        return s.getName() + ":" + s.getType().getName();
    }

    static String relKey(AlloyRelation r) {
        StringBuilder sb = new StringBuilder(r.getName()).append(':');
        boolean first = true;
        for (AlloyType t : r.getTypes()) {
            if (!first)
                sb.append("->");
            first = false;
            sb.append(t.getName());
        }
        return sb.toString();
    }

    static Map<String,Object> typeDoc(AlloyModel m, AlloyType t) {
        Map<String,Object> d = obj();
        d.put("name", t.getName());
        AlloyType sup = m.getSuperType(t);
        d.put("super", sup == null ? null : sup.getName());
        d.put("is_one", t.isOne);
        d.put("is_abstract", t.isAbstract);
        d.put("is_builtin", t.isBuiltin);
        d.put("is_private", t.isPrivate);
        d.put("is_meta", t.isMeta);
        d.put("is_enum", t.isEnum);
        d.put("is_var", t.isVar);
        return d;
    }

    static Map<String,Object> dumpModel(VizState vs, AlloyInstance inst, AlloyProjection proj) {
        Map<String,Object> d = obj();
        d.put("commandname", inst.commandname);
        d.put("is_metamodel", inst.isMetamodel);
        d.put("tracelen", inst.tracelen);
        d.put("looplen", inst.looplen);

        // what the projection menu offers (original model)
        List<Object> orig = new ArrayList<>();
        for (AlloyType t : inst.model.getTypes()) {
            Map<String,Object> td = typeDoc(inst.model, t);
            td.put("can_project", vs.canProject(t));
            td.put("atom_count", inst.type2atoms(t).size());
            orig.add(td);
        }
        d.put("original_types", orig);

        List<Object> projected = new ArrayList<>();
        for (AlloyType t : vs.getProjectedTypes())
            projected.add(t.getName());
        d.put("projected_types", projected);
        List<Object> pmap = new ArrayList<>();
        for (AlloyType t : proj.getProjectedTypes()) {
            Map<String,Object> e = obj();
            e.put("type", t.getName());
            AlloyAtom a = proj.getProjectedAtom(t);
            e.put("atom", a == null ? null : a.toString());
            pmap.add(e);
        }
        d.put("projection", pmap);

        // the projected instance the graph maker works on
        AlloyInstance pi = StaticProjector.project(inst, proj);
        AlloyModel m = pi.model;
        List<Object> types = new ArrayList<>();
        for (AlloyType t : m.getTypes())
            types.add(typeDoc(m, t));
        d.put("types", types);
        List<Object> sets = new ArrayList<>();
        for (AlloySet s : m.getSets()) {
            Map<String,Object> sd = obj();
            sd.put("key", setKey(s));
            sd.put("is_private", s.isPrivate);
            sd.put("is_meta", s.isMeta);
            sd.put("is_var", s.isVar);
            sd.put("is_skolem", s.isSkolem);
            List<Object> atoms = new ArrayList<>();
            for (AlloyAtom a : pi.set2atoms(s))
                atoms.add(a.toString());
            sd.put("atoms", atoms);
            sets.add(sd);
        }
        d.put("sets", sets);
        List<Object> rels = new ArrayList<>();
        for (AlloyRelation r : m.getRelations()) {
            Map<String,Object> rd = obj();
            rd.put("key", relKey(r));
            rd.put("is_private", r.isPrivate);
            rd.put("is_meta", r.isMeta);
            rd.put("is_var", r.isVar);
            rd.put("is_skolem", r.isSkolem);
            List<Object> tuples = new ArrayList<>();
            for (AlloyTuple tu : pi.relation2tuples(r)) {
                List<Object> row = new ArrayList<>();
                for (AlloyAtom a : tu.getAtoms())
                    row.add(a.toString());
                tuples.add(row);
            }
            rd.put("tuples", tuples);
            rels.add(rd);
        }
        d.put("relations", rels);
        List<Object> nonEmpty = new ArrayList<>();
        for (Object e : m.getNonEmpty())
            nonEmpty.add(e instanceof AlloyType ? "type:" + ((AlloyType) e).getName() : e instanceof AlloySet ? "set:" + setKey((AlloySet) e) : "rel:" + relKey((AlloyRelation) e));
        Collections.sort((List) nonEmpty);
        d.put("non_empty", nonEmpty);
        List<Object> atoms = new ArrayList<>();
        for (AlloyAtom a : pi.getAllAtoms()) {
            Map<String,Object> ad = obj();
            ad.put("atom", a.toString());
            ad.put("type", a.getType().getName());
            ad.put("viz_name", a.getVizName(vs, vs.number.resolve(a.getType())));
            List<Object> in = new ArrayList<>();
            for (AlloySet s : pi.atom2sets(a))
                in.add(setKey(s));
            ad.put("sets", in);
            atoms.add(ad);
        }
        d.put("atoms", atoms);
        return d;
    }

    static Map<String,Object> nodeDoc(GraphNode n, int id) {
        Map<String,Object> d = obj();
        d.put("id", id);
        d.put("uuid", n.uuid == null ? null : n.uuid.toString());
        @SuppressWarnings("unchecked" )
        List<String> labels = (List<String>) get(n, "labels");
        d.put("labels", labels == null ? null : new ArrayList<Object>(labels));
        d.put("color", hex((Color) get(n, "color")));
        d.put("font_bold", get(n, "fontBold"));
        d.put("style", enumName(get(n, "style")));
        d.put("shape", enumName(get(n, "shape")));
        return d;
    }

    static Map<String,Object> edgeDoc(GraphEdge e, int id, Map<Object,Integer> nodeIds) {
        Map<String,Object> d = obj();
        d.put("id", id);
        d.put("a", nodeIds.get(get(e, "a")));
        d.put("b", nodeIds.get(get(e, "b")));
        d.put("uuid", e.uuid == null ? null : e.uuid.toString());
        d.put("group", e.group == null ? null : e.group.toString());
        d.put("label", get(e, "label"));
        d.put("color", hex((Color) get(e, "color")));
        d.put("style", enumName(get(e, "style")));
        d.put("ahead", get(e, "ahead"));
        d.put("bhead", get(e, "bhead"));
        d.put("weight", get(e, "weight"));
        return d;
    }

    static Map<String,Object> dumpGraph(Graph g, Map<Object,Integer> nodeIds, Map<Object,Integer> edgeIds) {
        Map<String,Object> d = obj();
        d.put("default_scale", get(g, "defaultScale"));
        List<Object> nodes = new ArrayList<>();
        for (GraphNode n : g.nodes) {
            nodeIds.put(n, nodeIds.size());
            nodes.add(nodeDoc(n, nodeIds.get(n)));
        }
        d.put("nodes", nodes);
        List<Object> edges = new ArrayList<>();
        for (GraphEdge e : g.edges) {
            edgeIds.put(e, edgeIds.size());
            edges.add(edgeDoc(e, edgeIds.get(e), nodeIds));
        }
        d.put("edges", edges);
        List<Object> legends = new ArrayList<>();
        @SuppressWarnings("unchecked" )
        Map<Object,Pair<String,Color>> lg = (Map<Object,Pair<String,Color>>) get(g, "legends");
        for (Map.Entry<Object,Pair<String,Color>> e : lg.entrySet()) {
            Map<String,Object> ld = obj();
            ld.put("key", String.valueOf(e.getKey()));
            ld.put("label", e.getValue().a);
            ld.put("color", hex(e.getValue().b));
            legends.add(ld);
        }
        d.put("legends", legends);
        return d;
    }

    static Map<String,Object> dumpLayout(Graph g, Map<Object,Integer> nodeIds, Map<Object,Integer> edgeIds) {
        Map<String,Object> d = obj();
        // ids for virtual nodes/edges created by the layout, in final list order
        for (GraphNode n : g.nodes)
            if (!nodeIds.containsKey(n))
                nodeIds.put(n, nodeIds.size());
        for (GraphEdge e : g.edges)
            if (!edgeIds.containsKey(e))
                edgeIds.put(e, edgeIds.size());
        d.put("left", getInt(g, "left"));
        d.put("top", getInt(g, "top"));
        d.put("bottom", getInt(g, "bottom"));
        d.put("total_width", getInt(g, "totalWidth"));
        d.put("total_height", getInt(g, "totalHeight"));
        List<Object> layers = new ArrayList<>();
        @SuppressWarnings("unchecked" )
        List<List<GraphNode>> ll = (List<List<GraphNode>>) get(g, "layerlist");
        for (List<GraphNode> layer : ll) {
            List<Object> ids = new ArrayList<>();
            for (GraphNode n : layer)
                ids.add(nodeIds.get(n));
            layers.add(ids);
        }
        d.put("layers", layers);
        List<Object> nodes = new ArrayList<>();
        for (GraphNode n : g.nodes) {
            Map<String,Object> nd = obj();
            nd.put("id", nodeIds.get(n));
            nd.put("dummy", get(n, "shape") == null);
            nd.put("x", getInt(n, "centerX"));
            nd.put("y", getInt(n, "centerY"));
            nd.put("width", getInt(n, "width"));
            nd.put("height", getInt(n, "height"));
            nd.put("side", getInt(n, "side"));
            nd.put("updown", getInt(n, "updown"));
            nd.put("reserved", getInt(n, "reserved"));
            nd.put("yshift", getInt(n, "yShift"));
            nd.put("layer", getInt(n, "layer"));
            nd.put("pos", getInt(n, "pos"));
            nodes.add(nd);
        }
        d.put("nodes", nodes);
        List<Object> edges = new ArrayList<>();
        for (GraphEdge e : g.edges) {
            Map<String,Object> ed = obj();
            ed.put("id", edgeIds.get(e));
            ed.put("a", nodeIds.get(get(e, "a")));
            ed.put("b", nodeIds.get(get(e, "b")));
            ed.put("ahead", get(e, "ahead"));
            ed.put("bhead", get(e, "bhead"));
            Object path = get(e, "path"); // package-private Curve
            if (path == null) {
                ed.put("path", null);
            } else {
                List<Object> segs = new ArrayList<>();
                @SuppressWarnings("unchecked" )
                List<CubicCurve2D.Double> list = (List<CubicCurve2D.Double>) get(path, "list");
                for (CubicCurve2D.Double c : list) {
                    List<Object> s = new ArrayList<>();
                    s.add(c.x1);
                    s.add(c.y1);
                    s.add(c.ctrlx1);
                    s.add(c.ctrly1);
                    s.add(c.ctrlx2);
                    s.add(c.ctrly2);
                    s.add(c.x2);
                    s.add(c.y2);
                    segs.add(s);
                }
                ed.put("path", segs);
            }
            Object box = get(e, "labelbox");
            if (box == null) {
                ed.put("labelbox", null);
            } else {
                List<Object> b = new ArrayList<>();
                b.add(getInt(box, "x"));
                b.add(getInt(box, "y"));
                b.add(getInt(box, "w"));
                b.add(getInt(box, "h"));
                ed.put("labelbox", b);
            }
            edges.add(ed);
        }
        d.put("edges", edges);
        d.put("dot", g.toString());
        return d;
    }

    static final Class< ? >[] MAKER_CTOR = new Class< ? >[] {
                                                             Graph.class, AlloyInstance.class, VizState.class, AlloyProjection.class
    };

    /** One visualizer case -> one JSON document (schema 1). Never throws. */
    static String vizCase(String caseId, String xml, int state, String theme, String project) {
        Map<String,Object> doc = obj();
        doc.put("schema", 1);
        doc.put("tool", TOOL);
        doc.put("case", caseId);
        doc.put("status", "ok");
        doc.put("error", null);
        String stage = "model";
        try {
            AlloyInstance inst = StaticInstanceReader.parseInstance(new File(xml), state);
            VizState vs = makeState(inst, theme);
            if (project != null && !project.isEmpty() && !project.equals("-"))
                for (String name : project.split(",")) {
                    AlloyType t = inst.model.hasType(name);
                    if (t == null)
                        throw new IllegalArgumentException("projection type not in the model: " + name);
                    vs.project(t); // silently ignored by the GUI if !canProject(t)
                }
            AlloyProjection proj = makeProjection(vs);
            doc.put("model", dumpModel(vs, inst, proj));

            stage = "graph";
            // StaticGraphMaker.produceGraph minus the GraphViewer (which only calls layout())
            VizState view = new VizState(vs);
            Graph graph = new Graph(view.getFontSize() / 12.0D);
            Constructor<StaticGraphMaker> ctor = StaticGraphMaker.class.getDeclaredConstructor(MAKER_CTOR);
            ctor.setAccessible(true);
            try {
                ctor.newInstance(graph, inst, view, proj);
            } catch (InvocationTargetException e) {
                throw e.getCause();
            }
            // 6.2.0 jar (git 794226d). NOTE: reference/alloy-java (master) has a newer
            // findNonIntAtoms/"No atoms found" variant here; the jar is the judge.
            if (graph.nodes.size() == 0)
                new GraphNode(graph, "", "Due to your theme settings, every atom is hidden.", "Please click Theme and adjust your settings.");
            Map<Object,Integer> nodeIds = new IdentityHashMap<>();
            Map<Object,Integer> edgeIds = new IdentityHashMap<>();
            doc.put("graph", dumpGraph(graph, nodeIds, edgeIds));

            stage = "layout";
            graph.layout(); // GraphViewer constructor
            doc.put("layout", dumpLayout(graph, nodeIds, edgeIds));
        } catch (VirtualMachineError ex) {
            // StackOverflowError / OutOfMemoryError depend on -Xss/-Xmx and the machine: never a golden
            throw ex;
        } catch (Throwable ex) {
            doc.put("status", "error");
            Map<String,Object> err = obj();
            err.put("kind", ex.getClass().getSimpleName());
            err.put("stage", stage);
            err.put("msg", String.valueOf(ex.getMessage()));
            doc.put("error", err);
        }
        StringBuilder sb = new StringBuilder();
        json(sb, doc);
        return sb.toString();
    }

    // ------------------------------------------------------------------ input XML generation

    /**
     * Solves one command with Java and writes the XML the way SimpleGUI does
     * (SimpleReporter.writeXML: macros = root.getAllReachableUserDefinedFunc()),
     * but without the embedded &lt;source&gt; files (the visualizer does not need them).
     */
    static String dumpXml(String als, int idx, String outXml) {
        Map<String,Object> d = obj();
        d.put("xml", outXml);
        try {
            CompModule world = CompUtil.parseEverything_fromFile(A4Reporter.NOP, null, als);
            Command c = world.getAllCommands().get(idx);
            A4Options opt = new A4Options();
            opt.solver = SATFactory.get("sat4j");
            opt.originalFilename = als;
            A4Solution sol = TranslateAlloyToKodkod.execute_command(A4Reporter.NOP, world.getAllReachableSigs(), c, opt);
            if (!sol.satisfiable()) {
                d.put("ok", false);
                d.put("error", "UNSAT");
            } else {
                File f = new File(outXml);
                if (f.getParentFile() != null)
                    f.getParentFile().mkdirs();
                sol.writeXML(outXml, world.getAllReachableUserDefinedFunc(), null);
                d.put("ok", true);
                d.put("temporal", sol.getMaxTrace() >= 0);
                d.put("trace_length", sol.getTraceLength());
                d.put("loop", sol.getLoopState());
            }
        } catch (Throwable ex) {
            d.put("ok", false);
            d.put("error", ex.toString());
        }
        StringBuilder sb = new StringBuilder();
        json(sb, d);
        return sb.toString();
    }

    // ------------------------------------------------------------------ main

    public static void main(String[] args) throws Exception {
        System.setProperty("java.awt.headless", "true");
        out = new PrintStream(new FileOutputStream(FileDescriptor.out), true, "UTF-8");
        System.setOut(System.err); // keep stdout = our JSON only
        installFakeMetrics();
        if (args.length >= 1 && args[0].equals("--batch")) {
            BufferedReader br = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
            for (String line; (line = br.readLine()) != null;) {
                if (line.trim().isEmpty())
                    continue;
                String[] p = line.split("\t", -1);
                out.println(vizCase(p[0], p[1], Integer.parseInt(p[2]), p[3], p.length > 4 ? p[4] : "-"));
            }
            return;
        }
        if (args.length >= 1 && args[0].equals("--dump-xml")) {
            BufferedReader br = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
            for (String line; (line = br.readLine()) != null;) {
                if (line.trim().isEmpty())
                    continue;
                String[] p = line.split("\t", -1);
                out.println(dumpXml(p[0], Integer.parseInt(p[1]), p[2]));
            }
            return;
        }
        String caseId = "adhoc", xml = null, theme = "default", project = "-";
        int state = 0;
        for (int i = 0; i < args.length; i++) {
            switch (args[i]) {
                case "--json" :
                    break; // accepted so that `alloy-rs viz` argument lists work unchanged
                case "--case" :
                    caseId = args[++i];
                    break;
                case "--xml" :
                    xml = args[++i];
                    break;
                case "--state" :
                    state = Integer.parseInt(args[++i]);
                    break;
                case "--theme" :
                    theme = args[++i];
                    break;
                case "--project" :
                    project = args[++i];
                    break;
                default :
                    System.err.println("unknown argument " + args[i]);
                    System.exit(2);
            }
        }
        if (xml == null) {
            System.err.println("usage: VizOracle --xml F [--state N] [--theme default|magic|thm:F] [--project T1,T2] [--case ID]");
            System.exit(2);
        }
        out.println(vizCase(caseId, xml, state, theme, project));
    }
}
