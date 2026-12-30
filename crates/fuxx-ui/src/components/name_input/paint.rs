//! The one-line box drawn: its text, selection and caret, and the window's text input while focused.

use super::*;

/// Paints the text and caret, and registers the box as the window's text input while focused.
pub(super) struct NameText {
    pub(super) input: Entity<NameInput>,
}

impl IntoElement for NameText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for NameText {
    type RequestLayoutState = ();
    type PrepaintState = Option<ShapedLine>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let style = window.text_style();
        let run = TextRun {
            len: input.text.len(),
            font: style.font(),
            color: style.color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        // The IME's marked text is underlined, as macOS expects.
        let runs: Vec<TextRun> = match input.marked.clone() {
            Some(marked) => [
                TextRun {
                    len: marked.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked.len(),
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: input.text.len() - marked.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|r| r.len > 0)
            .collect(),
            None => vec![run],
        };
        let font_size = style.font_size.to_pixels(window.rem_size());
        Some(
            window
                .text_system()
                .shape_line(input.text.clone().into(), font_size, &runs, None),
        )
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        line: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(line) = line.take() else { return };
        let (focus_handle, caret_index, selection, caret_on) = {
            let input = self.input.read(cx);
            (
                input.focus_handle.clone(),
                input.caret(),
                input.selection(),
                input.blink.on(),
            )
        };
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        // A name wider than the box scrolls left so the caret stays visible (at the end: the
        // end; nearer the start, less).
        let caret_width = px(crate::components::cursor_look::BAR);
        let overflow = (line.width() + caret_width - bounds.size.width).max(px(0.));
        let to_caret = line.x_for_index(caret_index) + caret_width - bounds.size.width;
        let origin = point(
            bounds.left() - to_caret.clamp(px(0.), overflow),
            bounds.top(),
        );
        let line_height = window.line_height();
        // A selection is shaded behind the text.
        if !selection.is_empty() {
            let left = origin.x + line.x_for_index(selection.start);
            let right = origin.x + line.x_for_index(selection.end);
            let shade = cx.theme().ui().selection;
            window.paint_quad(fill(
                Bounds::from_corners(point(left, bounds.top()), point(right, bounds.bottom())),
                hsla(shade),
            ));
        }
        line.paint(origin, line_height, TextAlign::Left, None, window, cx)
            .ok();
        if focus_handle.is_focused(window) && caret_on {
            let x = origin.x + line.x_for_index(caret_index);
            let color = window.text_style().color;
            window.paint_quad(fill(
                Bounds::new(
                    point(x, bounds.top()),
                    size(caret_width, bounds.size.height),
                ),
                color,
            ));
        }
        self.input.update(cx, |input, _| {
            input.last_line = Some(line);
            input.last_origin = Some(origin);
            input.last_bounds = Some(bounds);
        });
    }
}

/// `why` Enter was refused, just under the box and over whatever is there.
pub(super) fn refusal(why: SharedString, ui: &crate::theme::UiColors) -> gpui::Div {
    use crate::components::popup::{Placement, placed};
    use crate::theme::tokens::text;
    let line = div()
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(hsla(ui.panel))
        .border_1()
        .border_color(hsla(ui.panel_border))
        .text_size(px(text::UI))
        .text_color(hsla(ui.menu_danger))
        .whitespace_nowrap()
        .child(crate::components::over_page::surface(px(6.0), px(1.0)))
        .child(why);
    let under = Placement::here().offset(point(px(0.0), px(6.0)));
    div()
        .absolute()
        .top_full()
        .left_0()
        .child(placed(under.snap(px(6.0)).over(), line))
}
