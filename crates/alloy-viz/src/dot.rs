//! Port of `edu.mit.csail.sdg.alloy4graph.{DotColor,DotPalette,DotShape,DotStyle,DotDirection}`: the
//! enums that name Graphviz attributes and the display text the GUI shows. Icons (`OurUtil.loadIcon`)
//! are GUI-only and are not ported; the crate stays UI-free.
//!
//! Palette index: Java's `DotColor.colors` list holds one entry per `DotPalette` in declaration order
//! (`getDotText` walks `DotPalette.values()`), and falls back to entry 0 when the list is shorter
//! (MAGIC, WHITE, BLACK, GRAY-style single entries).

/// Java `DotPalette` (declaration order = ordinal; `DotColor` tables are indexed by it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotPalette {
    Classic,
    Standard,
    Martha,
    Neon,
    TolLight,
}

impl DotPalette {
    /// `DotPalette.values()` in Java order.
    pub const ALL: [DotPalette; 5] = [
        DotPalette::Classic,
        DotPalette::Standard,
        DotPalette::Martha,
        DotPalette::Neon,
        DotPalette::TolLight,
    ];

    /// Java `DotPalette.getDisplayedText()` / `toString()`.
    pub fn displayed_text(self) -> &'static str {
        match self {
            DotPalette::Classic => "Classic",
            DotPalette::Standard => "Standard",
            DotPalette::Martha => "Martha",
            DotPalette::Neon => "Neon",
            DotPalette::TolLight => "Tol",
        }
    }

    /// Java `DotPalette.parse`: matches `toString()` exactly, `None` otherwise.
    pub fn parse(x: &str) -> Option<DotPalette> {
        DotPalette::ALL.into_iter().find(|d| d.displayed_text() == x)
    }

    /// Ordinal (index into the per-palette tables).
    pub fn ordinal(self) -> usize {
        DotPalette::ALL.iter().position(|d| *d == self).unwrap_or(0)
    }
}

/// Java `DotColor` (declaration order matters for `values_without` and the GUI menu).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotColor {
    Magic,
    Yellow,
    Green,
    Blue,
    Red,
    Gray,
    White,
    Black,
}

impl DotColor {
    /// `DotColor.values()` in Java order.
    pub const ALL: [DotColor; 8] = [
        DotColor::Magic,
        DotColor::Yellow,
        DotColor::Green,
        DotColor::Blue,
        DotColor::Red,
        DotColor::Gray,
        DotColor::White,
        DotColor::Black,
    ];

    /// Java `DotColor.colors` (the constructor arguments after the display text), one row per color.
    /// Index = `DotPalette::ordinal`; a shorter row falls back to entry 0 (see module docs).
    fn dot_names(self) -> &'static [&'static str] {
        match self {
            DotColor::Magic => &["magic"],
            DotColor::Yellow => &["gold", "yellow", "lightgoldenrod", "yellow", "tol_light_yellow"],
            DotColor::Green => &["limegreen", "green2", "darkolivegreen2", "chartreuse2", "tol_light_green"],
            DotColor::Blue => &["cornflowerblue", "blue", "cadetblue", "cyan", "tol_light_blue"],
            DotColor::Red => &["palevioletred", "red", "salmon", "magenta", "tol_light_red"],
            DotColor::Gray => &["lightgray", "lightgray", "lightgray", "lightgray", "tol_light_gray"],
            DotColor::White => &["white"],
            DotColor::Black => &["black"],
        }
    }

    /// Java `DotColor.toString()` / `getDisplayedText()`.
    pub fn displayed_text(self) -> &'static str {
        match self {
            DotColor::Magic => "Magic",
            DotColor::Yellow => "Yellow",
            DotColor::Green => "Green",
            DotColor::Blue => "Blue",
            DotColor::Red => "Red",
            DotColor::Gray => "Gray",
            DotColor::White => "White",
            DotColor::Black => "Black",
        }
    }

    /// Java `DotColor.parse`: matches `toString()` exactly, `None` otherwise.
    pub fn parse(x: &str) -> Option<DotColor> {
        DotColor::ALL.into_iter().find(|d| d.displayed_text() == x)
    }

    /// Java `DotColor.valuesWithout(exclude)`.
    pub fn values_without(exclude: DotColor) -> Vec<DotColor> {
        DotColor::ALL.into_iter().filter(|d| *d != exclude).collect()
    }

    /// Java `DotColor.getDotText(pal)`: the Graphviz color name for a palette.
    pub fn dot_text(self, pal: DotPalette) -> &'static str {
        let names = self.dot_names();
        names.get(pal.ordinal()).copied().unwrap_or(names[0])
    }

    /// Java `DotColor.getColor(pal)`: RGB of the Graphviz name; unknown names are black.
    pub fn color(self, pal: DotPalette) -> (u8, u8, u8) {
        rgb_of(self.dot_text(pal))
    }
}

/// The `if/else if` chain of `DotColor.getColor` (names → RGB); unknown names give black.
fn rgb_of(name: &str) -> (u8, u8, u8) {
    match name {
        "palevioletred" => (222, 113, 148),
        "red" => (255, 0, 0),
        "tol_light_red" => (204, 102, 119),
        "salmon" => (255, 130, 115),
        "magenta" => (255, 0, 255),
        "limegreen" => (49, 207, 49),
        "green2" => (0, 239, 0),
        "tol_light_green" => (170, 170, 0),
        "darkolivegreen2" => (189, 239, 107),
        "chartreuse2" => (115, 239, 0),
        "gold" => (255, 215, 0),
        "yellow" => (255, 255, 0),
        "tol_light_yellow" => (238, 221, 136),
        "lightgoldenrod" => (239, 223, 132),
        "cornflowerblue" => (99, 150, 239),
        "blue" => (0, 0, 255),
        "tol_light_blue" => (119, 170, 221),
        "cadetblue" => (90, 158, 165),
        "cyan" => (0, 255, 255),
        "lightgray" => (214, 214, 214),
        "tol_light_gray" => (221, 221, 221),
        "white" => (255, 255, 255),
        _ => (0, 0, 0),
    }
}

/// Java `DotShape` (display name, Graphviz shape name).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotShape {
    Ellipse,
    Box,
    Circle,
    Egg,
    Triangle,
    Diamond,
    Trapezoid,
    Parallelogram,
    House,
    Hexagon,
    Octagon,
    DoubleCircle,
    DoubleOctagon,
    TripleOctagon,
    InvTriangle,
    InvHouse,
    InvTrapezoid,
    MDiamond,
    MSquare,
    MCircle,
}

impl DotShape {
    /// Java `DotShape` enum constant name (`DOUBLE_CIRCLE`, ...), as the harness prints it.
    // Java: DotShape.name()
    pub fn constant_name(self) -> &'static str {
        match self {
            DotShape::Ellipse => "ELLIPSE",
            DotShape::Box => "BOX",
            DotShape::Circle => "CIRCLE",
            DotShape::Egg => "EGG",
            DotShape::Triangle => "TRIANGLE",
            DotShape::Diamond => "DIAMOND",
            DotShape::Trapezoid => "TRAPEZOID",
            DotShape::Parallelogram => "PARALLELOGRAM",
            DotShape::House => "HOUSE",
            DotShape::Hexagon => "HEXAGON",
            DotShape::Octagon => "OCTAGON",
            DotShape::DoubleCircle => "DOUBLE_CIRCLE",
            DotShape::DoubleOctagon => "DOUBLE_OCTAGON",
            DotShape::TripleOctagon => "TRIPLE_OCTAGON",
            DotShape::InvTriangle => "INV_TRIANGLE",
            DotShape::InvHouse => "INV_HOUSE",
            DotShape::InvTrapezoid => "INV_TRAPEZOID",
            DotShape::MDiamond => "M_DIAMOND",
            DotShape::MSquare => "M_SQUARE",
            DotShape::MCircle => "M_CIRCLE",
        }
    }

    /// `DotShape.values()` in Java order.
    pub const ALL: [DotShape; 20] = [
        DotShape::Ellipse,
        DotShape::Box,
        DotShape::Circle,
        DotShape::Egg,
        DotShape::Triangle,
        DotShape::Diamond,
        DotShape::Trapezoid,
        DotShape::Parallelogram,
        DotShape::House,
        DotShape::Hexagon,
        DotShape::Octagon,
        DotShape::DoubleCircle,
        DotShape::DoubleOctagon,
        DotShape::TripleOctagon,
        DotShape::InvTriangle,
        DotShape::InvHouse,
        DotShape::InvTrapezoid,
        DotShape::MDiamond,
        DotShape::MSquare,
        DotShape::MCircle,
    ];

    /// Java `DotShape.getDisplayedText()` / `toString()` (the `name` field).
    pub fn displayed_text(self) -> &'static str {
        match self {
            DotShape::Ellipse => "Ellipse",
            DotShape::Box => "Box",
            DotShape::Circle => "Circle",
            DotShape::Egg => "Egg",
            DotShape::Triangle => "Triangle",
            DotShape::Diamond => "Diamond",
            DotShape::Trapezoid => "Trapezoid",
            DotShape::Parallelogram => "Parallelogram",
            DotShape::House => "House",
            DotShape::Hexagon => "Hexagon",
            DotShape::Octagon => "Octagon",
            DotShape::DoubleCircle => "Dbl Circle",
            DotShape::DoubleOctagon => "Dbl Octagon",
            DotShape::TripleOctagon => "Tpl Octagon",
            DotShape::InvTriangle => "Inv Triangle",
            DotShape::InvHouse => "Inv House",
            DotShape::InvTrapezoid => "Inv Trapezoid",
            DotShape::MDiamond => "Lined Diamond",
            DotShape::MSquare => "Lined Square",
            DotShape::MCircle => "Lined Circle",
        }
    }

    /// Java `DotShape.getDotText()`: the Graphviz `shape=` name.
    pub fn dot_text(self) -> &'static str {
        match self {
            DotShape::Ellipse => "ellipse",
            DotShape::Box => "box",
            DotShape::Circle => "circle",
            DotShape::Egg => "egg",
            DotShape::Triangle => "triangle",
            DotShape::Diamond => "diamond",
            DotShape::Trapezoid => "trapezium",
            DotShape::Parallelogram => "parallelogram",
            DotShape::House => "house",
            DotShape::Hexagon => "hexagon",
            DotShape::Octagon => "octagon",
            DotShape::DoubleCircle => "doublecircle",
            DotShape::DoubleOctagon => "doubleoctagon",
            DotShape::TripleOctagon => "tripleoctagon",
            DotShape::InvTriangle => "invtriangle",
            DotShape::InvHouse => "invhouse",
            DotShape::InvTrapezoid => "invtrapezium",
            DotShape::MDiamond => "Mdiamond",
            DotShape::MSquare => "Msquare",
            DotShape::MCircle => "Mcircle",
        }
    }

    /// Java `DotShape.parse`: matches the display name (`d.name.equals(x)`), `None` otherwise.
    pub fn parse(x: &str) -> Option<DotShape> {
        DotShape::ALL.into_iter().find(|d| d.displayed_text() == x)
    }
}

/// Java `DotStyle`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotStyle {
    Solid,
    Dashed,
    Dotted,
    Bold,
}

impl DotStyle {
    /// `DotStyle.values()` in Java order.
    pub const ALL: [DotStyle; 4] = [DotStyle::Solid, DotStyle::Dashed, DotStyle::Dotted, DotStyle::Bold];

    /// Java `DotStyle.getDisplayedText()` / `toString()`.
    pub fn displayed_text(self) -> &'static str {
        match self {
            DotStyle::Solid => "Solid",
            DotStyle::Dashed => "Dashed",
            DotStyle::Dotted => "Dotted",
            DotStyle::Bold => "Bold",
        }
    }

    /// Java `DotStyle.getDotText()`: the Graphviz `style=` name.
    pub fn dot_text(self) -> &'static str {
        match self {
            DotStyle::Solid => "solid",
            DotStyle::Dashed => "dashed",
            DotStyle::Dotted => "dotted",
            DotStyle::Bold => "bold",
        }
    }

    /// Java `DotStyle.parse`: matches the display name, `None` otherwise.
    pub fn parse(x: &str) -> Option<DotStyle> {
        DotStyle::ALL.into_iter().find(|d| d.displayed_text() == x)
    }
}

/// Java `DotDirection` (arrow direction of an edge).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DotDirection {
    Forward,
    Back,
    Both,
}

impl DotDirection {
    /// `DotDirection.values()` in Java order.
    pub const ALL: [DotDirection; 3] = [DotDirection::Forward, DotDirection::Back, DotDirection::Both];

    /// Java `DotDirection.getDotText()`: the Graphviz `dir=` name.
    pub fn dot_text(self) -> &'static str {
        match self {
            DotDirection::Forward => "forward",
            DotDirection::Back => "back",
            DotDirection::Both => "both",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_index_selects_dot_names() {
        assert_eq!(DotColor::Yellow.dot_text(DotPalette::Classic), "gold");
        assert_eq!(DotColor::Yellow.dot_text(DotPalette::Martha), "lightgoldenrod");
        assert_eq!(DotColor::Yellow.dot_text(DotPalette::TolLight), "tol_light_yellow");
        // single-entry rows fall back to entry 0
        assert_eq!(DotColor::Magic.dot_text(DotPalette::Neon), "magic");
        assert_eq!(DotColor::White.dot_text(DotPalette::Standard), "white");
    }

    #[test]
    fn colors_and_unknown_names() {
        assert_eq!(DotColor::Red.color(DotPalette::Classic), (222, 113, 148));
        assert_eq!(DotColor::White.color(DotPalette::Classic), (255, 255, 255));
        // "magic" is not an RGB name in Java's chain, so it is black
        assert_eq!(DotColor::Magic.color(DotPalette::Classic), (0, 0, 0));
    }

    #[test]
    fn parse_and_values() {
        assert_eq!(DotColor::parse("Gray"), Some(DotColor::Gray));
        assert_eq!(DotColor::parse("gray"), None);
        assert_eq!(DotPalette::parse("Tol"), Some(DotPalette::TolLight));
        assert_eq!(DotShape::parse("Dbl Circle"), Some(DotShape::DoubleCircle));
        assert_eq!(DotShape::DoubleCircle.dot_text(), "doublecircle");
        assert_eq!(DotStyle::parse("Bold"), Some(DotStyle::Bold));
        assert_eq!(DotColor::values_without(DotColor::Magic).len(), 7);
        assert_eq!(DotDirection::Both.dot_text(), "both");
    }
}
