//! The rows a List or a `StreamTable` shows for its height, and its cursor, both held by
//! key so rows coming, going and moving don't shift what you look at.

/// Rows in the order shown, read by place and by key.
pub(crate) trait Order {
    /// How many rows there are.
    fn len(&self) -> usize;
    /// The key of the row at `place`.
    fn key(&self, place: usize) -> Option<&str>;
    /// Where the row of `key` is.
    fn place(&self, key: &str) -> Option<usize>;
}

/// What to draw this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct View {
    /// The row on the first line. It's -1 when the view is at the very
    /// top under a header, which pushes the rows down a line.
    pub(crate) top: isize,
    /// The cursor's row.
    pub(crate) cursor: usize,
}

impl View {
    /// The row on line `line`, if one's there.
    pub(crate) fn row(self, line: usize, len: usize) -> Option<usize> {
        let line = isize::try_from(line).ok()?;
        usize::try_from(self.top + line).ok().filter(|r| *r < len)
    }
}

/// The cursor and the first row in view, kept between frames.
#[derive(Clone, Debug, Default)]
pub(crate) struct Window {
    /// The cursor's row.
    cursor: Option<String>,
    /// The cursor's place last frame, where it stays if its row goes.
    at: usize,
    /// The row on the first line, when the view isn't at the top.
    anchor: Option<String>,
    /// The first line's row, as last kept.
    top: isize,
    /// Whether the view was off the very top when last kept. Under a
    /// header the very top is -1, and 0 has the header over the first
    /// row, so `top` alone can't say.
    scrolled: bool,
    /// Lines last drawn, for page moves.
    pub(crate) lines: usize,
    /// The cursor and the lines when the view was last kept. A frame at
    /// another size with the cursor where it was shows what fits there
    /// and keeps the view as it was, so a resize there and back shows
    /// the same rows.
    kept: Option<(Option<String>, usize)>,
}

impl Window {
    /// The cursor's key, once a frame placed it.
    pub(crate) fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }

    /// The cursor's place last frame.
    pub(crate) fn at(&self) -> usize {
        self.at
    }

    /// The row on the first line, as last kept.
    pub(crate) fn first_line(&self) -> usize {
        usize::try_from(self.top.max(0)).unwrap_or(0)
    }

    /// Moves the cursor to `place`. Gives the row's key if that's a
    /// different row.
    pub(crate) fn go(&mut self, order: &(impl Order + ?Sized), place: usize) -> Option<String> {
        let n = order.len();
        if n == 0 {
            return None;
        }
        let place = place.min(n - 1);
        let key = order.key(place)?.to_owned();
        self.at = place;
        if self.cursor.as_deref() == Some(key.as_str()) {
            return None;
        }
        self.cursor = Some(key.clone());
        Some(key)
    }

    /// Puts the row at `top` on the first line, as near as the rows let it
    /// and the cursor stays in view. Above the first row is the very top.
    fn scroll_to(&mut self, order: &(impl Order + ?Sized), top: isize) {
        self.top = top.max(0);
        self.scrolled = top > 0;
        self.anchor = usize::try_from(top)
            .ok()
            .and_then(|t| order.key(t))
            .map(ToOwned::to_owned);
    }

    /// `z z`, `z t` and `z b`: the cursor's row to the middle, the top or
    /// the bottom of the view.
    pub(crate) fn scroll_row(&mut self, order: &(impl Order + ?Sized), c: char) {
        let signed = |n: usize| isize::try_from(n).unwrap_or(isize::MAX);
        let lines = signed(self.lines.max(1));
        let above = match c {
            't' => 0,
            'b' => lines - 1,
            _ => lines / 2,
        };
        self.scroll_to(order, signed(self.at) - above);
    }

    /// Renames the rows it holds by key, for rows made again in another
    /// shape where each row is still there under a new key. One `rename`
    /// has no new key for falls back to its place.
    pub(crate) fn rekey(&mut self, rename: impl Fn(&str) -> Option<String>) {
        let swap = |key: &mut Option<String>| {
            if let Some(new) = key.as_deref().and_then(&rename) {
                *key = Some(new);
            }
        };
        swap(&mut self.cursor);
        swap(&mut self.anchor);
        if let Some((cursor, _)) = &mut self.kept {
            swap(cursor);
        }
    }

    /// Puts the cursor at `place` when its row goes, not where it is now.
    pub(crate) fn fall_back(&mut self, place: usize) {
        self.at = place;
    }

    /// Places the cursor and the view in `lines` lines, the first
    /// `cover` of them under a header. At the very top the header pushes
    /// the rows down, and anywhere else it covers the top row.
    ///
    /// The view keeps its first row by key, so rows arriving above it
    /// don't move what you see. At the top it stays at the top, so new
    /// rows sorted first come into view. It moves only as far as it must
    /// to show the cursor.
    pub(crate) fn settle(
        &mut self,
        order: &(impl Order + ?Sized),
        lines: usize,
        cover: usize,
    ) -> View {
        self.lines = lines;
        let n = order.len();
        if n == 0 {
            self.cursor = None;
            self.anchor = None;
            self.at = 0;
            self.top = 0;
            self.scrolled = false;
            self.kept = None;
            return View::default();
        }
        let cursor = self
            .cursor
            .as_deref()
            .and_then(|key| order.place(key))
            .unwrap_or(self.at.min(n - 1));
        let cover = if lines > cover { cover } else { 0 };
        let signed = |v: usize| isize::try_from(v).unwrap_or(isize::MAX);
        let (c, h, cv) = (signed(cursor), signed(lines.max(1)), signed(cover));
        // At the very top the view stays there, so new rows sorted first
        // come into view. A header there pushes the rows down a line, so
        // it never hides the newest, even when it comes back with the
        // focus.
        let mut top = if self.scrolled {
            self.anchor
                .as_deref()
                .and_then(|key| order.place(key))
                .map_or(self.top, signed)
        } else {
            -cv
        };
        // No room left empty past the last row, unless the cursor needs it.
        top = top.min((signed(n) - h).max(0));
        if top > c - cv {
            top = c - cv;
        }
        if top < c - (h - 1) {
            top = c - (h - 1);
        }
        top = top.max(-cv);
        self.cursor = order.key(cursor).map(ToOwned::to_owned);
        self.at = cursor;
        let keep = match &self.kept {
            Some((was, kept_lines)) => *was != self.cursor || *kept_lines == lines,
            None => true,
        };
        if keep {
            self.top = top;
            self.scrolled = top > -cv;
            self.anchor = usize::try_from(top)
                .ok()
                .and_then(|t| order.key(t))
                .map(ToOwned::to_owned);
            self.kept = Some((self.cursor.clone(), lines));
        }
        View { top, cursor }
    }
}
