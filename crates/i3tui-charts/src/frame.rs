//! Where each piece of a chart goes in its box: the legend on top, the
//! panes stacked under it, the price axis down the right and the time
//! axis along the bottom.

use ratatui_core::layout::Rect;

/// A chart's pieces, in the cells of its box.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Frame {
    /// Each pane's plot, top to bottom. A pane with no room is left off
    /// the end.
    pub(crate) panes: Vec<Rect>,
    /// The column of the price axis's line, right of the plots.
    pub(crate) axis: u16,
    /// The column past the axis's last.
    pub(crate) right: u16,
    /// The legend's row, when there's room for it.
    pub(crate) legend: Option<u16>,
    /// The time axis's line, its labels on the row under it, when
    /// there's room for them.
    pub(crate) time: Option<u16>,
}

impl Frame {
    /// The pieces of a chart in `inner`, its panes sharing the rows by
    /// `shares`, with `axis` cells for the price axis.
    pub(crate) fn new(inner: Rect, shares: &[u16], axis: u16) -> Self {
        let legend = (inner.height >= 4).then_some(inner.y);
        let times = if inner.height >= 6 { 2 } else { 0 };
        let top = inner.y + u16::from(legend.is_some());
        let rest = inner
            .height
            .saturating_sub(u16::from(legend.is_some()) + times);
        let width = inner.width.saturating_sub(axis);
        // A line between each two panes, as many panes as have a row.
        let mut count = u16::try_from(shares.len()).unwrap_or(u16::MAX);
        while count > 1 && rest < count * 2 - 1 {
            count -= 1;
        }
        let gaps = count.saturating_sub(1);
        let rows = heights(&shares[..usize::from(count)], rest.saturating_sub(gaps));
        let mut panes = Vec::with_capacity(rows.len());
        let mut y = top;
        for h in rows {
            if h == 0 {
                break;
            }
            panes.push(Rect::new(inner.x, y, width, h));
            y += h + 1;
        }
        let bottom = panes.last().map_or(top, |p| p.bottom());
        Self {
            panes,
            axis: inner.x + width,
            right: inner.right(),
            legend,
            time: (times > 0 && width > 0).then_some(bottom),
        }
    }

    /// The plots' columns: where the panes start and how wide they are.
    pub(crate) fn columns(&self) -> (u16, u16) {
        self.panes.first().map_or((0, 0), |p| (p.x, p.width))
    }

    /// The price axis beside `pane`: from its line to the right edge.
    pub(crate) fn axis_of(&self, pane: Rect) -> Rect {
        Rect::new(
            self.axis,
            pane.y,
            self.right.saturating_sub(self.axis),
            pane.height,
        )
    }

    /// The pane at row `y`, with its place and rect.
    pub(crate) fn pane_at(&self, y: u16) -> Option<(usize, Rect)> {
        self.panes
            .iter()
            .copied()
            .enumerate()
            .find(|(_, p)| (p.y..p.bottom()).contains(&y))
    }
}

/// `rows` shared out by `shares`, a share of 0 counted as 1: a row each
/// first when there are enough, the rest by share, the rows left by
/// rounding given to the largest remainders first.
pub(crate) fn heights(shares: &[u16], rows: u16) -> Vec<u16> {
    let shares: Vec<u32> = shares.iter().map(|s| u32::from((*s).max(1))).collect();
    let whole: u32 = shares.iter().sum();
    if whole == 0 {
        return Vec::new();
    }
    let count = u32::try_from(shares.len()).unwrap_or(u32::MAX);
    let first = u32::from(u32::from(rows) >= count);
    let rows32 = u32::from(rows) - first * count;
    let mut out: Vec<u32> = shares.iter().map(|s| first + rows32 * s / whole).collect();
    let mut left = u32::from(rows).saturating_sub(out.iter().sum::<u32>());
    let mut order: Vec<usize> = (0..shares.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(rows32 * shares[*i] % whole));
    for i in order {
        if left == 0 {
            break;
        }
        out[i] += 1;
        left -= 1;
    }
    out.into_iter()
        .map(|h| u16::try_from(h).unwrap_or(u16::MAX))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_shared_by_the_shares() {
        assert_eq!(heights(&[3, 1], 20), vec![15, 5]);
        assert_eq!(heights(&[1, 1, 1], 10), vec![4, 3, 3]);
        assert_eq!(heights(&[0, 0], 3), vec![2, 1]);
        assert_eq!(heights(&[], 10), Vec::<u16>::new());
    }

    #[test]
    fn panes_with_no_room_are_left_off() {
        let frame = Frame::new(Rect::new(0, 0, 40, 6), &[3, 1, 1], 8);
        // 6 rows: legend, 3 left for panes and the time axis's 2.
        assert_eq!(frame.legend, Some(0));
        assert_eq!(frame.panes.len(), 2);
        assert_eq!(frame.panes[0], Rect::new(0, 1, 32, 1));
        assert_eq!(frame.time, Some(4));
    }
}
