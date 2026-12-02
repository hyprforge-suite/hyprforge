//! A setting row's two halves — what it is, and what sets it — laid side by
//! side or one over the other, by the width the row is *given*.
//!
//! Layout only. It draws, hit-tests and passes events to the two children as a
//! `Row` would, in the same order (the label first, the control second), so
//! focus order and hit-testing are what they were; the one thing it decides is
//! where the control goes.
//!
//! The width asked about is the one the row has, not the window's: a row in a
//! narrow column of a wide window stacks, and a wide row in a narrow window
//! does not. `iced` has no query for that — a widget cannot ask its parent how
//! wide it will be — which is why this is a widget and not a function of a
//! view: layout is the one place the width is known, and it is known once per
//! layout pass, which is the whole cost.

use iced::advanced::layout::{Limits, Node};
use iced::advanced::mouse;
use iced::advanced::overlay;
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Layout, Shell, Widget};
use iced::{Element, Event, Length, Point, Rectangle, Size, Vector};

/// Below this a row's control goes under its label, at 100%. Scaled with the
/// text: larger type needs more room before label and control can share a line.
pub(crate) const STACK_BELOW: f32 = 520.0;

/// The least a label is worth beside its control, at 100%: room for
/// "When the power button is pressed" at 15. Under it the control moves.
pub(crate) const MIN_LABEL: f32 = 240.0;

/// The label, and the control that may sit beside it or under it.
pub(crate) struct Adaptive<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    /// `[label]`, or `[label, control]`.
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    /// Between the two on a line.
    spacing: f32,
    /// Between the two when stacked.
    stack_gap: f32,
    /// The width of the whole row below which they stack, and how much of the
    /// row's width is outside what this widget is given (the padding), so the
    /// comparison is with the row's own width.
    stack_below: f32,
    outside: f32,
    /// The least width a label is worth. A row stacks only when it is under
    /// `stack_below` *and* the control beside it would leave the label less
    /// than this: a switch or a short field fits beside any label at any
    /// width Settings runs at, and only a wide control is worth moving.
    min_label: f32,
    /// The widest a control is laid out: a control that asks for the full
    /// width with no cap of its own is held to this, inline or stacked, so it
    /// can never leave the label no width at all.
    control_cap: f32,
    /// The least height of the pair on a line.
    floor: f32,
    /// Where a stacked control starts: under the label's words.
    indent: f32,
}

impl<'a, Message, Theme, Renderer> Adaptive<'a, Message, Theme, Renderer> {
    pub(crate) fn new(
        label: Element<'a, Message, Theme, Renderer>,
        control: Option<Element<'a, Message, Theme, Renderer>>,
    ) -> Self {
        let mut children = vec![label];
        children.extend(control);
        Self { children, spacing: 16.0, stack_gap: 8.0, stack_below: STACK_BELOW, outside: 0.0, min_label: 0.0, control_cap: f32::INFINITY, floor: 0.0, indent: 0.0 }
    }

    pub(crate) fn spacing(mut self, spacing: f32, stack_gap: f32) -> Self {
        (self.spacing, self.stack_gap) = (spacing, stack_gap);
        self
    }

    /// Stack when the row — this widget's width plus `outside` — is narrower
    /// than `below`.
    pub(crate) fn stack_below(mut self, below: f32, outside: f32) -> Self {
        (self.stack_below, self.outside) = (below, outside);
        self
    }

    /// `f32::NEG_INFINITY`: never stack.
    pub(crate) fn never_stacks(mut self) -> Self {
        self.stack_below = f32::NEG_INFINITY;
        self
    }

    /// See `min_label` and `control_cap`.
    pub(crate) fn squeeze(mut self, min_label: f32, control_cap: f32) -> Self {
        (self.min_label, self.control_cap) = (min_label, control_cap);
        self
    }

    pub(crate) fn floor(mut self, floor: f32) -> Self {
        self.floor = floor;
        self
    }

    pub(crate) fn indent(mut self, indent: f32) -> Self {
        self.indent = indent;
        self
    }
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Adaptive<'_, Message, Theme, Renderer>
where
    Renderer: renderer::Renderer,
{
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) -> Node {
        // No width to be given — a row inside something that shrinks to fit:
        // laid out as if it had exactly the width at which rows stop
        // stacking, so the node is finite and the row is inline at the
        // control's natural size rather than infinitely wide.
        let width = if limits.max().width.is_finite() {
            limits.max().width
        } else {
            (self.stack_below - self.outside).max(0.0)
        };
        let free = |w: f32| Limits::new(Size::ZERO, Size::new(w.max(0.0), f32::INFINITY));
        let (label, control) = self.children.split_at_mut(1);
        let (label_tree, control_tree) = tree.children.split_at_mut(1);
        let label = &mut label[0];
        let label_tree = &mut label_tree[0];
        let Some(control) = control.first_mut() else {
            let node = label.as_widget_mut().layout(label_tree, renderer, &free(width));
            let height = node.size().height.max(self.floor);
            let y = (height - node.size().height) / 2.0;
            return Node::with_children(Size::new(width, height), vec![node.move_to(Point::new(0.0, y))]);
        };
        let control_tree = &mut control_tree[0];
        // The control, laid out once at its natural size, capped; whether the
        // label can then still have its room decides which way the row goes.
        let control_room = width.min(self.control_cap);
        let natural = control.as_widget_mut().layout(control_tree, renderer, &free(control_room));
        let stacked = width + self.outside < self.stack_below
            && width - natural.size().width - self.spacing < self.min_label;
        if stacked {
            // The control under the label's words, at its own width — never
            // stretched, and never wider than what is left.
            let label_node = label.as_widget_mut().layout(label_tree, renderer, &free(width));
            let control_node = control.as_widget_mut().layout(control_tree, renderer, &free((width - self.indent).min(self.control_cap)));
            let top = label_node.size().height + self.stack_gap;
            let height = top + control_node.size().height;
            let control_node = control_node.move_to(Point::new(self.indent, top));
            return Node::with_children(Size::new(width, height), vec![label_node, control_node]);
        }
        let control_node = natural;
        let room = width - control_node.size().width - self.spacing;
        let label_node = label.as_widget_mut().layout(label_tree, renderer, &free(room));
        let height = self.floor.max(label_node.size().height).max(control_node.size().height);
        let label_y = (height - label_node.size().height) / 2.0;
        let control_node =
            control_node.clone().move_to(Point::new(width - control_node.size().width, (height - control_node.size().height) / 2.0));
        Node::with_children(Size::new(width, height), vec![label_node.move_to(Point::new(0.0, label_y)), control_node])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        // As a `Row` does it: a container, then its children inside a
        // traversal, so focus moves through the label and then the control.
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .for_each(|((child, state), layout)| child.as_widget_mut().operate(state, layout, renderer, operation));
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        for ((child, state), layout) in self.children.iter_mut().zip(&mut tree.children).zip(layout.children()) {
            child.as_widget_mut().update(state, event, layout, cursor, renderer, clipboard, shell, viewport);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, state), layout)| child.as_widget().mouse_interaction(state, layout, cursor, viewport, renderer))
            .max()
            .unwrap_or_default()
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        for ((child, state), layout) in self.children.iter().zip(&tree.children).zip(layout.children()) {
            child.as_widget().draw(state, renderer, theme, style, layout, cursor, viewport);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(&mut self.children, tree, layout, renderer, viewport, translation)
    }
}

impl<'a, Message, Theme, Renderer> From<Adaptive<'a, Message, Theme, Renderer>> for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: renderer::Renderer + 'a,
{
    fn from(adaptive: Adaptive<'a, Message, Theme, Renderer>) -> Self {
        Element::new(adaptive)
    }
}
