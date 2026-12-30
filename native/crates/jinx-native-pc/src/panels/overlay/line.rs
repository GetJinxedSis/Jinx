//! The frame rate in a small box, while no panel says it (F4, the menu's "FPS at the top"): the small panel without its details, at the same place.
use std::sync::Arc;

use super::super::Pane;
use super::small::Said;
use super::{Overlay, Says, look};
use crate::settings;

#[derive(Default)]
pub(in super::super) struct Line(Overlay);

impl Line {
    /// The box for a picture of this size. None: there is no frame yet, or it cannot be painted.
    pub(in super::super) fn pane(&mut self, frame: Option<f32>, shown: Option<u32>, picture: [u32; 2]) -> Option<Arc<Pane>> {
        let says = Says::Little(Said::of(Some(frame?), None, shown, false));
        let painted = self.0.painted(says, look::now(), picture, settings::panel_scale(), !settings::panel_left());
        painted.inspect_err(|why| tracing::debug!("panels: the frame rate: {why}")).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_lies_where_the_small_panel_does() {
        assert!(Line::default().pane(None, None, [2560, 1440]).is_none());
        let pane = Line::default().pane(Some(16.9), Some(118), [2560, 1440]).unwrap();
        let small = Overlay::default().painted(Says::Little(Said::of(Some(16.9), Some(20.0), Some(118), true)), look::now(), [2560, 1440], 1.0, false).unwrap();
        assert_eq!((pane.at, pane.size[1]), (small.at, small.size[1]));
        assert!(pane.size[0] < small.size[0]);
    }
}
