import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Composite;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.GraphicsConfiguration;
import java.awt.Image;
import java.awt.Paint;
import java.awt.Rectangle;
import java.awt.RenderingHints;
import java.awt.Shape;
import java.awt.Stroke;
import java.awt.font.FontRenderContext;
import java.awt.font.GlyphVector;
import java.awt.geom.AffineTransform;
import java.awt.geom.PathIterator;
import java.awt.geom.Point2D;
import java.awt.geom.RoundRectangle2D;
import java.awt.image.BufferedImageOp;
import java.awt.image.ImageObserver;
import java.awt.image.RenderedImage;
import java.awt.image.renderable.RenderableImage;
import java.text.AttributedCharacterIterator;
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
import java.util.Arrays;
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
import edu.mit.csail.sdg.translator.A4SolutionReader;
import edu.mit.csail.sdg.translator.A4Tuple;
import edu.mit.csail.sdg.translator.A4TupleSet;
import edu.mit.csail.sdg.ast.Func;
import edu.mit.csail.sdg.alloy4.XMLNode;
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
 * <li>draw : what GraphViewer paints at its initial zoom (Graph.draw through a recording Graphics2D)</li>
 * </ol>
 * Font metrics are replaced by a fixed synthetic metric (see FakeMetrics) so the layout is
 * independent of installed fonts and of the OS; the Rust port must use the same metric in
 * harness mode.
 *
 * <pre>
 * java -cp "dist.jar;classes" VizOracle --batch            (stdin: case\txml\tstate\ttheme\tproject)
 * java -cp "dist.jar;classes" VizOracle [--json] --case ID --xml F [--state N] [--theme T] [--project A,B]
 * java -cp "dist.jar;classes" VizOracle --dump-xml         (stdin: als\tcmdIndex\toutXml)
 * java -cp "dist.jar;classes" VizOracle --perf [WARM REPS]  (stdin as --batch; per-case pipeline time, no JSON dumps)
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

    // ------------------------------------------------------------------ level 4: draw (what GraphViewer paints)

    /**
     * A Graphics2D that records what {@code Graph.draw} paints, in device coordinates (the current transform applied),
     * with the colour and stroke in effect. State (transform, colour, stroke, font, clip, hints) lives in a real
     * Graphics2D it delegates to. Ops: stroke_path / fill_path (Polygon, GeneralPath, CubicCurve2D via PathIterator),
     * rect / fill_rect, round_rect / fill_round_rect (Rectangle2D / RoundRectangle2D), line, arc / fill_arc, text.
     * Anything else is recorded as {@code unsupported:<method>} so a gap is visible instead of silently missing.
     */
    static final class Recorder extends Graphics2D {

        final Graphics2D   g;
        final List<Object> ops;

        Recorder(Graphics2D g, List<Object> ops) {
            this.g = g;
            this.ops = ops;
        }

        private AffineTransform tx() {
            AffineTransform t = g.getTransform();
            if (t.getShearX() != 0 || t.getShearY() != 0)
                throw new IllegalStateException("rotated or sheared transform while drawing");
            return t;
        }

        private List<Object> pt(double x, double y) {
            Point2D p = tx().transform(new Point2D.Double(x, y), null);
            List<Object> l = new ArrayList<>();
            l.add(p.getX());
            l.add(p.getY());
            return l;
        }

        private List<Object> box(double x, double y, double w, double h) {
            AffineTransform t = tx();
            List<Object> l = pt(x, y);
            l.add(w * t.getScaleX());
            l.add(h * t.getScaleY());
            return l;
        }

        private Map<String,Object> strokeDoc() {
            Stroke s = g.getStroke();
            Map<String,Object> d = obj();
            if (!(s instanceof BasicStroke)) {
                d.put("kind", s.getClass().getName());
                return d;
            }
            BasicStroke b = (BasicStroke) s;
            d.put("width", (double) b.getLineWidth());
            d.put("cap", b.getEndCap());
            d.put("join", b.getLineJoin());
            d.put("miter", (double) b.getMiterLimit());
            float[] dash = b.getDashArray();
            if (dash == null) {
                d.put("dash", null);
            } else {
                List<Object> l = new ArrayList<>();
                for (float f : dash)
                    l.add((double) f);
                d.put("dash", l);
            }
            d.put("phase", (double) b.getDashPhase());
            return d;
        }

        private Map<String,Object> op(String kind, boolean stroked) {
            Map<String,Object> d = obj();
            d.put("op", kind);
            d.put("color", hex(g.getColor()));
            if (stroked)
                d.put("stroke", strokeDoc());
            ops.add(d);
            return d;
        }

        private List<Object> path(Shape s) {
            List<Object> segs = new ArrayList<>();
            double[] c = new double[6];
            for (PathIterator it = s.getPathIterator(tx()); !it.isDone(); it.next()) {
                int type = it.currentSegment(c);
                int n = type == PathIterator.SEG_MOVETO || type == PathIterator.SEG_LINETO ? 2 : type == PathIterator.SEG_QUADTO ? 4 : type == PathIterator.SEG_CUBICTO ? 6 : 0;
                List<Object> seg = new ArrayList<>();
                seg.add(new String[] {
                                      "M", "L", "Q", "C", "Z"
                }[type]);
                for (int i = 0; i < n; i++)
                    seg.add(c[i]);
                segs.add(seg);
            }
            return segs;
        }

        private void shape(Shape s, boolean fill) {
            if (s instanceof RoundRectangle2D) {
                RoundRectangle2D r = (RoundRectangle2D) s;
                Map<String,Object> d = op(fill ? "fill_round_rect" : "round_rect", !fill);
                d.put("box", box(r.getX(), r.getY(), r.getWidth(), r.getHeight()));
                d.put("arc", box(0, 0, r.getArcWidth(), r.getArcHeight()).subList(2, 4));
            } else if (s instanceof Rectangle2D) {
                Rectangle2D r = (Rectangle2D) s;
                op(fill ? "fill_rect" : "rect", !fill).put("box", box(r.getX(), r.getY(), r.getWidth(), r.getHeight()));
            } else {
                op(fill ? "fill_path" : "stroke_path", !fill).put("path", path(s));
            }
        }

        private void arc(boolean fill, int x, int y, int w, int h, int start, int extent) {
            Map<String,Object> d = op(fill ? "fill_arc" : "arc", !fill);
            d.put("box", box(x, y, w, h));
            d.put("start", start);
            d.put("extent", extent);
        }

        private void text(String s, double x, double y) {
            Map<String,Object> d = op("text", false);
            d.put("text", s);
            d.put("at", pt(x, y));
            Font f = g.getFont();
            d.put("bold", f.isBold());
            d.put("size", f.getSize2D() * tx().getScaleY());
        }

        private void unsupported(String what) {
            op("unsupported:" + what, false);
        }

        // recorded drawing
        @Override
        public void draw(Shape s) {
            shape(s, false);
        }

        @Override
        public void fill(Shape s) {
            shape(s, true);
        }

        @Override
        public void drawLine(int x1, int y1, int x2, int y2) {
            Map<String,Object> d = op("line", true);
            d.put("from", pt(x1, y1));
            d.put("to", pt(x2, y2));
        }

        @Override
        public void drawArc(int x, int y, int w, int h, int start, int extent) {
            arc(false, x, y, w, h, start, extent);
        }

        @Override
        public void fillArc(int x, int y, int w, int h, int start, int extent) {
            arc(true, x, y, w, h, start, extent);
        }

        @Override
        public void drawString(String s, int x, int y) {
            text(s, x, y);
        }

        @Override
        public void drawString(String s, float x, float y) {
            text(s, x, y);
        }

        // drawing Graph.draw does not use: recorded as unsupported
        @Override
        public void drawString(AttributedCharacterIterator it, int x, int y) {
            unsupported("drawString(ACI)");
        }

        @Override
        public void drawString(AttributedCharacterIterator it, float x, float y) {
            unsupported("drawString(ACI)");
        }

        @Override
        public void drawGlyphVector(GlyphVector gv, float x, float y) {
            unsupported("drawGlyphVector");
        }

        @Override
        public boolean drawImage(Image img, AffineTransform xform, ImageObserver obs) {
            unsupported("drawImage");
            return true;
        }

        @Override
        public void drawImage(BufferedImage img, BufferedImageOp op, int x, int y) {
            unsupported("drawImage");
        }

        @Override
        public void drawRenderedImage(RenderedImage img, AffineTransform xform) {
            unsupported("drawRenderedImage");
        }

        @Override
        public void drawRenderableImage(RenderableImage img, AffineTransform xform) {
            unsupported("drawRenderableImage");
        }

        @Override
        public boolean drawImage(Image img, int x, int y, ImageObserver o) {
            unsupported("drawImage");
            return true;
        }

        @Override
        public boolean drawImage(Image img, int x, int y, int w, int h, ImageObserver o) {
            unsupported("drawImage");
            return true;
        }

        @Override
        public boolean drawImage(Image img, int x, int y, Color bg, ImageObserver o) {
            unsupported("drawImage");
            return true;
        }

        @Override
        public boolean drawImage(Image img, int x, int y, int w, int h, Color bg, ImageObserver o) {
            unsupported("drawImage");
            return true;
        }

        @Override
        public boolean drawImage(Image img, int dx1, int dy1, int dx2, int dy2, int sx1, int sy1, int sx2, int sy2, ImageObserver o) {
            unsupported("drawImage");
            return true;
        }

        @Override
        public boolean drawImage(Image img, int dx1, int dy1, int dx2, int dy2, int sx1, int sy1, int sx2, int sy2, Color bg, ImageObserver o) {
            unsupported("drawImage");
            return true;
        }

        @Override
        public void fillRect(int x, int y, int w, int h) {
            unsupported("fillRect");
        }

        @Override
        public void clearRect(int x, int y, int w, int h) {
            unsupported("clearRect");
        }

        @Override
        public void drawRoundRect(int x, int y, int w, int h, int aw, int ah) {
            unsupported("drawRoundRect");
        }

        @Override
        public void fillRoundRect(int x, int y, int w, int h, int aw, int ah) {
            unsupported("fillRoundRect");
        }

        @Override
        public void drawOval(int x, int y, int w, int h) {
            unsupported("drawOval");
        }

        @Override
        public void fillOval(int x, int y, int w, int h) {
            unsupported("fillOval");
        }

        @Override
        public void drawPolyline(int[] xs, int[] ys, int n) {
            unsupported("drawPolyline");
        }

        @Override
        public void drawPolygon(int[] xs, int[] ys, int n) {
            unsupported("drawPolygon");
        }

        @Override
        public void fillPolygon(int[] xs, int[] ys, int n) {
            unsupported("fillPolygon");
        }

        @Override
        public void copyArea(int x, int y, int w, int h, int dx, int dy) {
            unsupported("copyArea");
        }

        // state: delegated
        @Override
        public Graphics create() {
            return new Recorder((Graphics2D) g.create(), ops);
        }

        @Override
        public void dispose() {
            g.dispose();
        }

        @Override
        public boolean hit(Rectangle rect, Shape s, boolean onStroke) {
            return g.hit(rect, s, onStroke);
        }

        @Override
        public GraphicsConfiguration getDeviceConfiguration() {
            return g.getDeviceConfiguration();
        }

        @Override
        public void setComposite(Composite comp) {
            g.setComposite(comp);
        }

        @Override
        public void setPaint(Paint paint) {
            g.setPaint(paint);
        }

        @Override
        public void setStroke(Stroke s) {
            g.setStroke(s);
        }

        @Override
        public void setRenderingHint(RenderingHints.Key k, Object v) {
            g.setRenderingHint(k, v);
        }

        @Override
        public Object getRenderingHint(RenderingHints.Key k) {
            return g.getRenderingHint(k);
        }

        @Override
        public void setRenderingHints(Map< ? , ? > hints) {
            g.setRenderingHints(hints);
        }

        @Override
        public void addRenderingHints(Map< ? , ? > hints) {
            g.addRenderingHints(hints);
        }

        @Override
        public RenderingHints getRenderingHints() {
            return g.getRenderingHints();
        }

        @Override
        public void translate(int x, int y) {
            g.translate(x, y);
        }

        @Override
        public void translate(double x, double y) {
            g.translate(x, y);
        }

        @Override
        public void rotate(double theta) {
            g.rotate(theta);
        }

        @Override
        public void rotate(double theta, double x, double y) {
            g.rotate(theta, x, y);
        }

        @Override
        public void scale(double sx, double sy) {
            g.scale(sx, sy);
        }

        @Override
        public void shear(double shx, double shy) {
            g.shear(shx, shy);
        }

        @Override
        public void transform(AffineTransform t) {
            g.transform(t);
        }

        @Override
        public void setTransform(AffineTransform t) {
            g.setTransform(t);
        }

        @Override
        public AffineTransform getTransform() {
            return g.getTransform();
        }

        @Override
        public Paint getPaint() {
            return g.getPaint();
        }

        @Override
        public Composite getComposite() {
            return g.getComposite();
        }

        @Override
        public void setBackground(Color c) {
            g.setBackground(c);
        }

        @Override
        public Color getBackground() {
            return g.getBackground();
        }

        @Override
        public Stroke getStroke() {
            return g.getStroke();
        }

        @Override
        public void clip(Shape s) {
            g.clip(s);
        }

        @Override
        public FontRenderContext getFontRenderContext() {
            return g.getFontRenderContext();
        }

        @Override
        public Color getColor() {
            return g.getColor();
        }

        @Override
        public void setColor(Color c) {
            g.setColor(c);
        }

        @Override
        public void setPaintMode() {
            g.setPaintMode();
        }

        @Override
        public void setXORMode(Color c) {
            g.setXORMode(c);
        }

        @Override
        public Font getFont() {
            return g.getFont();
        }

        @Override
        public void setFont(Font f) {
            g.setFont(f);
        }

        @Override
        public FontMetrics getFontMetrics(Font f) {
            return g.getFontMetrics(f);
        }

        @Override
        public Rectangle getClipBounds() {
            return g.getClipBounds();
        }

        @Override
        public void clipRect(int x, int y, int w, int h) {
            g.clipRect(x, y, w, h);
        }

        @Override
        public void setClip(int x, int y, int w, int h) {
            g.setClip(x, y, w, h);
        }

        @Override
        public Shape getClip() {
            return g.getClip();
        }

        @Override
        public void setClip(Shape clip) {
            g.setClip(clip);
        }
    }

    /** GraphViewer.paintComponent at its initial zoom (scale = graph.defaultScale), no selection. */
    static Map<String,Object> dumpDraw(Graph graph) throws Throwable {
        double scale = (Double) get(graph, "defaultScale");
        List<Object> ops = new ArrayList<>();
        BufferedImage img = new BufferedImage(1, 1, BufferedImage.TYPE_INT_ARGB);
        Recorder rec = new Recorder(img.createGraphics(), ops);
        rec.scale(scale, scale);
        Method draw = Graph.class.getDeclaredMethod("draw", Artist.class, double.class, Object.class, boolean.class);
        draw.setAccessible(true);
        try {
            draw.invoke(graph, new Artist(rec), scale, null, true);
        } catch (InvocationTargetException e) {
            throw e.getCause();
        }
        Map<String,Object> d = obj();
        d.put("scale", scale);
        d.put("ops", ops);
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

            stage = "draw";
            doc.put("draw", dumpDraw(graph));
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

    // ------------------------------------------------------------------ visualizer timing (TASKS_GUI G5.5)

    /**
     * The pipeline of {@link #vizCase} without the JSON dumps: parse the XML, theme + projection, StaticGraphMaker,
     * Graph.layout(), Graph.draw through the recording Graphics2D. Returns the nanoseconds spent in each stage
     * (model, graph, layout, draw); throws what the pipeline throws.
     */
    static long[] timeCaseOnce(String xml, int state, String theme, String project) throws Throwable {
        long[] ns = new long[4];
        long t0 = System.nanoTime();
        AlloyInstance inst = StaticInstanceReader.parseInstance(new File(xml), state);
        VizState vs = makeState(inst, theme);
        if (project != null && !project.isEmpty() && !project.equals("-"))
            for (String name : project.split(",")) {
                AlloyType t = inst.model.hasType(name);
                if (t == null)
                    throw new IllegalArgumentException("projection type not in the model: " + name);
                vs.project(t);
            }
        AlloyProjection proj = makeProjection(vs);
        long t1 = System.nanoTime();
        VizState view = new VizState(vs);
        Graph graph = new Graph(view.getFontSize() / 12.0D);
        Constructor<StaticGraphMaker> ctor = StaticGraphMaker.class.getDeclaredConstructor(MAKER_CTOR);
        ctor.setAccessible(true);
        try {
            ctor.newInstance(graph, inst, view, proj);
        } catch (InvocationTargetException e) {
            throw e.getCause();
        }
        if (graph.nodes.size() == 0)
            new GraphNode(graph, "", "Due to your theme settings, every atom is hidden.", "Please click Theme and adjust your settings.");
        long t2 = System.nanoTime();
        graph.layout();
        long t3 = System.nanoTime();
        dumpDraw(graph); // records the paint ops (the Recorder), as the draw level does
        long t4 = System.nanoTime();
        ns[0] = t1 - t0;
        ns[1] = t2 - t1;
        ns[2] = t3 - t2;
        ns[3] = t4 - t3;
        return ns;
    }

    static double median(double[] xs) {
        double[] c = xs.clone();
        Arrays.sort(c);
        int n = c.length;
        return n == 0 ? 0 : (n % 2 == 1 ? c[n / 2] : (c[n / 2 - 1] + c[n / 2]) / 2);
    }

    static double ms(double ns) {
        return Math.round(ns / 1e4) / 100.0; // ms with 2 decimals
    }

    /**
     * {case, status, reps, ms, stage_ms{model,graph,layout,draw}}: medians over {@code reps} timed runs after
     * {@code warm} untimed ones. A case Java cannot visualize reports status "error" and no time.
     */
    static String perfCase(String caseId, String xml, int state, String theme, String project, int warm, int reps) {
        Map<String,Object> d = obj();
        d.put("case", caseId);
        try {
            for (int i = 0; i < warm; i++)
                timeCaseOnce(xml, state, theme, project);
            double[] tot = new double[reps];
            double[][] st = new double[4][reps];
            for (int i = 0; i < reps; i++) {
                long[] ns = timeCaseOnce(xml, state, theme, project);
                for (int k = 0; k < 4; k++) {
                    st[k][i] = ns[k];
                    tot[i] += ns[k];
                }
            }
            d.put("status", "ok");
            d.put("reps", reps);
            d.put("ms", ms(median(tot)));
            Map<String,Object> sm = obj();
            String[] names = {
                              "model", "graph", "layout", "draw"
            };
            for (int k = 0; k < 4; k++)
                sm.put(names[k], ms(median(st[k])));
            d.put("stage_ms", sm);
        } catch (VirtualMachineError ex) {
            throw ex;
        } catch (Throwable ex) {
            d.put("status", "error");
            d.put("msg", String.valueOf(ex));
        }
        StringBuilder sb = new StringBuilder();
        json(sb, d);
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


    /**
     * GUI XML macros (TASKS_GUI G4.1): SimpleGUI writes every zero-argument, relation-valued user function as a
     * {@code $name} skolem with ID {@code m<K>} in each instance block, and adds unroll blocks for past-time operators
     * (A4SolutionWriter.writeInstance). Reads alloy-rs's XML with Java's A4SolutionReader and checks, per instance
     * block, the macro skolems' labels, IDs, private flags and values (Java evaluates each function on the read
     * instance), and the number of instance blocks. Returns {ok, problems[]}.
     */
    static String checkGuiMacros(String als, String xml) {
        Map<String,Object> d = obj();
        List<Object> problems = new ArrayList<>();
        try {
            CompModule world = CompUtil.parseEverything_fromFile(A4Reporter.NOP, null, als);
            XMLNode root = new XMLNode(new File(xml));
            A4Solution sol = A4SolutionReader.read(world.getAllReachableSigs(), root);
            List<Func> macros = new ArrayList<>();
            int unrolls = 0;
            for (Func f : world.getAllReachableUserDefinedFunc())
                if (f.count() == 0 && f.call().type().hasTuple()) {
                    macros.add(f);
                    int dpt = f.getBody().pastDepth();
                    if (dpt > 0)
                        unrolls = Math.max(unrolls, dpt);
                }
            List<XMLNode> blocks = new ArrayList<>();
            for (XMLNode sub : root)
                if (sub.is("instance"))
                    blocks.add(sub);
            // the writer's own header values (the read-back solution counts the unroll blocks as trace states)
            int trace = blocks.isEmpty() ? 1 : Integer.parseInt(blocks.get(0).getAttribute("tracelength"));
            int loop = trace - (blocks.isEmpty() ? 1 : Integer.parseInt(blocks.get(0).getAttribute("looplength")));
            int expectedBlocks = trace + unrolls * (trace - loop);
            if (blocks.size() != expectedBlocks)
                problems.add("instance blocks: java expects " + expectedBlocks + " (trace " + trace + ", loop " + loop + ", unrolls " + unrolls + "), rust wrote " + blocks.size());
            for (int state = 0; state < blocks.size() && problems.size() < 20; state++) {
                List<XMLNode> got = new ArrayList<>();
                for (XMLNode sub : blocks.get(state))
                    if (sub.is("skolem") && sub.getAttribute("ID").startsWith("m"))
                        got.add(sub);
                if (got.size() != macros.size()) {
                    problems.add("state " + state + ": java expects " + macros.size() + " macro skolems, rust wrote " + got.size());
                    continue;
                }
                for (int k = 0; k < macros.size(); k++) {
                    Func f = macros.get(k);
                    XMLNode g = got.get(k);
                    String label = f.label;
                    while (label.length() > 0 && label.charAt(0) == '$')
                        label = label.substring(1);
                    label = "$" + label;
                    String where = "state " + state + " " + label;
                    if (!label.equals(g.getAttribute("label")))
                        problems.add(where + ": label rust=" + g.getAttribute("label"));
                    if (!("m" + k).equals(g.getAttribute("ID")))
                        problems.add(where + ": ID rust=" + g.getAttribute("ID") + " java=m" + k);
                    boolean priv = f.isPrivate != null;
                    if (priv != "yes".equals(g.getAttribute("private")))
                        problems.add(where + ": private java=" + priv);
                    java.util.TreeSet<String> want = new java.util.TreeSet<>(), have = new java.util.TreeSet<>();
                    Object v = sol.eval(f.call(), state);
                    if (v instanceof A4TupleSet)
                        for (A4Tuple t : (A4TupleSet) v) {
                            StringBuilder sb = new StringBuilder();
                            for (int i = 0; i < t.arity(); i++)
                                sb.append(i == 0 ? "" : "->").append(t.atom(i));
                            want.add(sb.toString());
                        }
                    for (XMLNode t : g)
                        if (t.is("tuple")) {
                            StringBuilder sb = new StringBuilder();
                            int i = 0;
                            for (XMLNode a : t)
                                if (a.is("atom"))
                                    sb.append(i++ == 0 ? "" : "->").append(a.getAttribute("label"));
                            have.add(sb.toString());
                        }
                    if (!want.equals(have))
                        problems.add(where + ": value java=" + want + " rust=" + have);
                }
            }
            d.put("ok", problems.isEmpty());
        } catch (VirtualMachineError ex) {
            throw ex;
        } catch (Throwable ex) {
            d.put("ok", false);
            problems.add("exception: " + ex);
        }
        d.put("problems", problems);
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
        if (args.length >= 1 && args[0].equals("--perf")) {
            int warm = args.length > 1 ? Integer.parseInt(args[1]) : 2;
            int reps = args.length > 2 ? Integer.parseInt(args[2]) : 5;
            List<String[]> cases = new ArrayList<>();
            BufferedReader br = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
            for (String line; (line = br.readLine()) != null;)
                if (!line.trim().isEmpty())
                    cases.add(line.split("	", -1));
            // JIT warm-up over the whole batch first: a GUI user's JVM has visualized before
            for (String[] p : cases)
                try {
                    timeCaseOnce(p[1], Integer.parseInt(p[2]), p[3], p.length > 4 ? p[4] : "-");
                } catch (Throwable ex) {
                    // reported below
                }
            for (String[] p : cases)
                out.println(perfCase(p[0], p[1], Integer.parseInt(p[2]), p[3], p.length > 4 ? p[4] : "-", warm, reps));
            return;
        }
        if (args.length >= 1 && args[0].equals("--check-gui-macros")) {
            BufferedReader br = new BufferedReader(new InputStreamReader(System.in, StandardCharsets.UTF_8));
            for (String line; (line = br.readLine()) != null;) {
                if (line.trim().isEmpty())
                    continue;
                String[] p = line.split("	", -1);
                out.println(checkGuiMacros(p[0], p[1]));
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
