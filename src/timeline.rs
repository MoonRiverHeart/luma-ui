use crate::{Color, Rect as R, Text, Ui, mix};
use std::time::{Duration, Instant};

/// Only an actual pointer hover can produce a tooltip. Keyboard preview
/// and selected unit are separate and never hold a popup open.
#[derive(Default)]
pub struct HoverDelay {
    entry: Option<(u64, Instant)>,
    dismissed: bool,
}
impl HoverDelay {
    /// The node under the pointer, even while its tooltip is dismissed.
    pub fn target(&self) -> Option<u64> {
        self.entry.map(|(key, _)| key)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
    /// The next wake-up delay, zero when visible, or None when dismissed.
    pub fn update(&mut self, target: Option<u64>, clicked: bool, now: Instant) -> Option<Duration> {
        let Some(id) = target else {
            self.clear();
            return None;
        };
        if self.entry.is_none_or(|(previous, _)| previous != id) {
            self.entry = Some((id, now));
            self.dismissed = false;
        }
        self.dismissed |= clicked;
        if self.dismissed {
            return None;
        }
        Some(
            Duration::from_millis(320).saturating_sub(now.saturating_duration_since(self.entry?.1)),
        )
    }
}

/// Shared label and state for compact and expanded timelines.
#[derive(Clone, Copy)]
pub struct TimelineItem<'a> {
    pub stamp: &'a str,
    pub title: &'a str,
    pub selected: bool,
    pub muted: bool,
}

#[derive(Clone, Copy)]
pub struct TimelineResponse {
    pub clicked: bool,
    pub hovered: bool,
}

impl Ui<'_> {
    /// Compact two-line node. Allocate 50 logical pixels with a one-pixel
    /// gap. First and last refer to the visible window of the timeline.
    #[track_caller]
    pub fn timeline_item(
        &mut self,
        row: R,
        item: TimelineItem<'_>,
        first: bool,
        last: bool,
    ) -> TimelineResponse {
        let t = self.theme;
        let row = self.widget_rect(row);
        let active = item.selected;
        let dot = row.x + 12.;
        let center = row.y + 14.;
        let start = if first { center } else { row.y };
        let bottom = if last { center } else { row.bottom() + 1. };
        let mut hovered = false;
        let clicked = self.row_action(row, |p, h, over, press| {
            hovered = h;
            if active || over > 0. || press > 0. {
                p.control(
                    R::new(row.x + 22., row.y, row.w - 22., row.h - 3.),
                    7.,
                    if active {
                        mix(t.background, t.accent, 0.15)
                    } else {
                        mix(t.surface, t.soft, over)
                    },
                );
            }
            p.line(&[(dot, start), (dot, bottom)], 1., t.border);
            p.circle(
                dot,
                center,
                (if active { 4.5 } else { 3. }) + over + press,
                if active { t.accent } else { t.muted },
            );
            if !active {
                p.circle(dot, center, 1.75, t.background);
            }
            p.text(
                R::new(row.x + 32., row.y + 3., row.w - 38., 20.),
                item.stamp,
                Text::new(11.5, t.muted),
            );
            let color = if item.muted {
                t.muted
            } else if active {
                t.accent
            } else {
                t.text
            };
            p.text(
                R::new(row.x + 32., row.y + 21., row.w - 38., 23.),
                item.title,
                Text::new(13., color),
            );
        });
        TimelineResponse { clicked, hovered }
    }

    /// Expanded timeline row, normally 74 logical pixels high. A marker
    /// fills the dot and colours the detail. The trailing action area is
    /// excluded from activation and returned for application controls.
    #[track_caller]
    pub fn timeline_card(
        &mut self,
        row: R,
        item: TimelineItem<'_>,
        detail: &str,
        marker: Option<Color>,
        trailing: f32,
    ) -> (TimelineResponse, R) {
        let t = self.theme;
        let row = self.widget_rect(row);
        let (x, y) = (row.x, row.y);
        let accent = marker.unwrap_or(t.accent);
        self.paint
            .line(&[(x + 12., y), (x + 12., row.bottom())], 1.5, t.border);
        self.paint.circle(x + 12., y + 31., 5., accent);
        if marker.is_none() {
            self.paint.circle(x + 12., y + 31., 3.2, t.background);
        }
        let block = R::new(x + 32., y + 1., row.w - 42., row.h - 9.);
        let width = trailing.clamp(0., block.w);
        let action = R::new(block.right() - width, block.y, width, block.h);
        let body = R::new(block.x, block.y, block.w - width, block.h);
        let mut hovered = false;
        let clicked = self.row_action(body, |p, h, over, press| {
            hovered = h;
            p.rounded(
                block,
                p.style().panel_radius.unwrap_or(10.),
                mix(t.surface, t.soft, if item.selected { 1. } else { over }),
            );
            let x = x + over * 3. - press * 1.5;
            let stamp = (body.w * 0.36).min(126.);
            p.text(
                R::new(x + 48., y + 7., stamp - 1., 25.),
                item.stamp,
                Text::new(13., t.muted),
            );
            p.text(
                R::new(x + 48. + stamp, y + 7., body.w - 34. - stamp, 25.),
                item.title,
                Text::new(15., if item.muted { t.muted } else { t.text }).bold(),
            );
            p.text(
                R::new(x + 48., y + 32., body.w - 42., 25.),
                detail,
                if marker.is_some() {
                    Text::new(13., accent)
                } else {
                    Text::new(12., t.muted)
                },
            );
        });
        (TimelineResponse { clicked, hovered }, action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tooltip_is_pointer_scoped_and_click_suppresses_it() {
        let mut hover = HoverDelay::default();
        let now = Instant::now();
        let later = now + Duration::from_millis(500);
        assert!(hover.update(Some(8), false, now).unwrap() > Duration::ZERO);
        assert_eq!(hover.update(Some(8), false, later), Some(Duration::ZERO));
        assert_eq!(hover.update(None, false, later), None);
        assert!(hover.entry.is_none());
        assert_eq!(hover.update(Some(8), true, later), None);
        assert_eq!(
            hover.update(Some(8), false, later + Duration::from_secs(1)),
            None
        );
    }

    #[test]
    fn clicking_card_action_does_not_select_the_row() {
        use crate::{Context, Event, Pixmap};
        let mut ctx = Context::default();
        let mut image = Pixmap::new(500, 130).unwrap();
        let mut frame = |ctx: &mut Context| {
            let mut result = [false; 3];
            ctx.render(&mut image, 1., |ui| {
                let item = TimelineItem {
                    stamp: "11:30",
                    title: "Deploy",
                    selected: false,
                    muted: false,
                };
                result[0] = ui
                    .timeline_item(R::new(0., 0., 500., 50.), item, true, true)
                    .clicked;
                let (card, slot) = ui.timeline_card(
                    R::new(0., 51., 500., 74.),
                    item,
                    "Note",
                    Some(0xff3399),
                    100.,
                );
                result[1] = card.clicked;
                result[2] = ui.clickable(slot, |_, _, _| {});
            });
            result
        };
        frame(&mut ctx);
        for (i, (x, y)) in [(90., 12.), (90., 85.), (460., 85.)]
            .into_iter()
            .enumerate()
        {
            for e in [Event::Move(x, y), Event::Down, Event::Up] {
                ctx.event(e);
            }
            assert_eq!(frame(&mut ctx), std::array::from_fn(|j| j == i));
        }
    }
}
