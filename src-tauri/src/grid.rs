use crate::models::{AppearanceSettings, PanelConfig, PanelKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridCellRect {
    pub col: usize,
    pub row: usize,
    pub col_span: usize,
    pub row_span: usize,
}

impl GridCellRect {
    pub fn right(&self) -> usize {
        self.col + self.col_span
    }

    pub fn bottom(&self) -> usize {
        self.row + self.row_span
    }

    pub fn overlaps(&self, other: &GridCellRect) -> bool {
        self.col < other.right()
            && self.right() > other.col
            && self.row < other.bottom()
            && self.bottom() > other.row
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GridMetrics {
    pub left: f64,
    pub top: f64,
    pub cols: usize,
    pub rows: usize,
    pub gap: f64,
    pub cell_w: f64,
    pub cell_h: f64,
}

impl GridMetrics {
    pub fn from_work_area(
        wx: f64,
        wy: f64,
        ww: f64,
        wh: f64,
        settings: &AppearanceSettings,
    ) -> Self {
        let cols = (settings.grid_columns as usize).clamp(3, 12);
        let rows = (settings.grid_rows as usize).clamp(2, 8);
        let margin = (settings.grid_margin as f64).clamp(6.0, 48.0);
        let gap = (settings.grid_gap as f64).clamp(4.0, 32.0);

        let left = wx + margin;
        let top = wy + margin;
        let usable_w = (ww - 2.0 * margin).max(320.0);
        let usable_h = (wh - 2.0 * margin).max(240.0);

        let cell_w = ((usable_w - (cols.saturating_sub(1)) as f64 * gap) / cols as f64).max(60.0);
        let cell_h = ((usable_h - (rows.saturating_sub(1)) as f64 * gap) / rows as f64).max(60.0);

        Self {
            left,
            top,
            cols,
            rows,
            gap,
            cell_w,
            cell_h,
        }
    }

    pub fn cell_rect(
        &self,
        col: usize,
        row: usize,
        col_span: usize,
        row_span: usize,
    ) -> (f64, f64, f64, f64) {
        let cs = col_span.clamp(1, self.cols);
        let rs = row_span.clamp(1, self.rows);
        let c = col.min(self.cols - cs);
        let r = row.min(self.rows - rs);

        let x = (self.left + c as f64 * (self.cell_w + self.gap)).round();
        let y = (self.top + r as f64 * (self.cell_h + self.gap)).round();
        let w = (cs as f64 * self.cell_w + (cs - 1) as f64 * self.gap).round();
        let h = (rs as f64 * self.cell_h + (rs - 1) as f64 * self.gap).round();
        (x, y, w, h)
    }

    pub fn snap_cells(&self, x: f64, y: f64, width: f64, height: f64) -> (usize, usize, usize, usize) {
        let step_x = self.cell_w + self.gap;
        let step_y = self.cell_h + self.gap;

        let col_span = (((width + self.gap) / step_x).round() as isize)
            .clamp(1, self.cols as isize) as usize;
        let row_span = (((height + self.gap) / step_y).round() as isize)
            .clamp(1, self.rows as isize) as usize;

        let max_col = (self.cols - col_span) as isize;
        let max_row = (self.rows - row_span) as isize;

        let col = (((x - self.left) / step_x).round() as isize).clamp(0, max_col) as usize;
        let row = (((y - self.top) / step_y).round() as isize).clamp(0, max_row) as usize;

        (col, row, col_span, row_span)
    }

    pub fn rect_to_grid(&self, x: f64, y: f64, w: f64, h: f64) -> GridCellRect {
        let (col, row, col_span, row_span) = self.snap_cells(x, y, w, h);
        GridCellRect {
            col,
            row,
            col_span,
            row_span,
        }
    }

    /// Resolves ALL overlaps after `anchor_id` was moved or resized (or added).
    /// - First locks `anchor_id` into its exact snapped target cell block.
    /// - For any overlapping neighbor:
    ///   1. Tries squeezing/trimming the overlapped side (e.g. expanding a widget rightward
    ///      shrinks the widget on its right smoothly!).
    ///   2. If squeezing isn't possible (e.g. completely covered or 1-cell wide), relocates
    ///      the neighbor to the closest free cell block, gracefully shrinking if the grid is tight.
    /// - Returns a list of `(panel_id, new_x, new_y, new_w, new_h)` for EVERY panel whose bounds changed.
    pub fn resolve_collisions(
        &self,
        panels: &mut [PanelConfig],
        anchor_id: Option<&str>,
    ) -> Vec<(String, f64, f64, f64, f64)> {
        let n = panels.len();
        if n == 0 {
            return Vec::new();
        }

        let mut rects: Vec<GridCellRect> = panels
            .iter()
            .map(|p| self.rect_to_grid(p.x, p.y, p.width, p.height))
            .collect();

        // Build processing order: anchor panel first, then remaining panels preserving stability
        let mut order: Vec<usize> = Vec::with_capacity(n);
        let anchor_idx = anchor_id.and_then(|aid| panels.iter().position(|p| p.id == aid));
        if let Some(ai) = anchor_idx {
            order.push(ai);
        }
        for i in 0..n {
            if Some(i) != anchor_idx {
                order.push(i);
            }
        }

        let mut occupied = vec![vec![false; self.cols]; self.rows];

        // If the total area of all panels exceeds total grid cells, shrink anchor slightly only if > grid
        let mut placed_rects: Vec<Option<GridCellRect>> = vec![None; n];

        for (step, &idx) in order.iter().enumerate() {
            let desired = rects[idx];
            if step == 0 && Some(idx) == anchor_idx {
                mark_occupied(&mut occupied, desired, true);
                placed_rects[idx] = Some(desired);
                continue;
            }

            // 1. If desired slot is completely free, keep it untouched!
            if is_slot_free(&occupied, desired, self.cols, self.rows) {
                mark_occupied(&mut occupied, desired, true);
                placed_rects[idx] = Some(desired);
                continue;
            }

            // 2. Try squeezing/trimming against the anchor (or any already-placed overlapping panel)
            let mut chosen: Option<GridCellRect> = None;
            if let Some(ai) = anchor_idx {
                if let Some(anchor_rect) = placed_rects[ai] {
                    if desired.overlaps(&anchor_rect) {
                        chosen = try_squeeze_from_overlap(
                            desired,
                            anchor_rect,
                            &occupied,
                            self.cols,
                            self.rows,
                        );
                    }
                }
            }

            // Also try squeezing against any placed overlapping block
            if chosen.is_none() {
                for other_opt in &placed_rects {
                    if let Some(other) = other_opt {
                        if desired.overlaps(other) {
                            if let Some(squeezed) = try_squeeze_from_overlap(
                                desired,
                                *other,
                                &occupied,
                                self.cols,
                                self.rows,
                            ) {
                                chosen = Some(squeezed);
                                break;
                            }
                        }
                    }
                }
            }

            // 3. Otherwise relocate to nearest free slot (same size first, then shrinking gracefully)
            if chosen.is_none() {
                chosen = find_nearest_free_slot(&occupied, self.cols, self.rows, desired);
            }

            // 4. Last resort: if grid is 100% full, squeeze the largest already-placed non-anchor panel by 1 cell
            if chosen.is_none() {
                if let Some(freed) =
                    steal_one_cell_from_largest(&mut occupied, &mut placed_rects, anchor_idx, self.cols, self.rows)
                {
                    chosen = Some(freed);
                }
            }

            let final_rect = chosen.unwrap_or(GridCellRect {
                col: desired.col.min(self.cols - 1),
                row: desired.row.min(self.rows - 1),
                col_span: 1,
                row_span: 1,
            });
            mark_occupied(&mut occupied, final_rect, true);
            placed_rects[idx] = Some(final_rect);
            rects[idx] = final_rect;
        }

        // Convert resolved grid rects back to pixel bounds and collect all changed panels
        let mut updates = Vec::new();
        for (i, p) in panels.iter_mut().enumerate() {
            if p.collapsed {
                continue;
            }
            if let Some(gr) = placed_rects[i] {
                let (nx, ny, nw, nh) = self.cell_rect(gr.col, gr.row, gr.col_span, gr.row_span);
                let changed = (p.x - nx).abs() > 2.0
                    || (p.y - ny).abs() > 2.0
                    || (p.width - nw).abs() > 2.0
                    || (p.height - nh).abs() > 2.0;
                if changed {
                    p.x = nx;
                    p.y = ny;
                    p.width = nw;
                    p.height = nh;
                    updates.push((p.id.clone(), nx, ny, nw, nh));
                }
            }
        }
        updates
    }

    pub fn preferred_span(&self, panel: &PanelConfig) -> (usize, usize) {
        let (pref_c, pref_r) = match panel.kind {
            PanelKind::IconContainer => {
                if panel.items.len() > 8 {
                    (2, 2)
                } else {
                    (2, 1)
                }
            }
            PanelKind::FolderPortal => (2, 2),
            PanelKind::SchoolSchedule if panel.view_mode == "grid" => (3, 2),
            PanelKind::SchoolSchedule => (2, 2),
            PanelKind::CalendarTasks => (2, 2),
            PanelKind::SystemMonitor => (2, 2),
            PanelKind::StickyNotes | PanelKind::RecentItems | PanelKind::ClipboardHistory => (2, 2),
            PanelKind::FavoritesDock => (2, 1),
            PanelKind::PomodoroTimer | PanelKind::Battery => (1, 1),
            PanelKind::ClockWeather | PanelKind::MediaControl | PanelKind::QuickDock => (2, 1),
        };

        let scaled_c = if self.cols >= 10 {
            (pref_c + 1).min(self.cols)
        } else if self.cols <= 4 {
            pref_c.min(2)
        } else {
            pref_c.min(self.cols)
        };
        let scaled_r = if self.rows >= 6 {
            (pref_r + 1).min(self.rows)
        } else {
            pref_r.min(self.rows)
        };
        (scaled_c.max(1), scaled_r.max(1))
    }

    /// Finds a clean non-overlapping slot for a newly spawned panel, squeezing an existing panel if needed.
    pub fn place_new_panel(
        &self,
        panels: &mut [PanelConfig],
        new_panel_id: &str,
    ) -> Vec<(String, f64, f64, f64, f64)> {
        let Some(new_idx) = panels.iter().position(|p| p.id == new_panel_id) else {
            return Vec::new();
        };

        let mut occupied = vec![vec![false; self.cols]; self.rows];
        for (i, p) in panels.iter().enumerate() {
            if i == new_idx || p.collapsed {
                continue;
            }
            let r = self.rect_to_grid(p.x, p.y, p.width, p.height);
            mark_occupied(&mut occupied, r, true);
        }

        let (pref_c, pref_r) = self.preferred_span(&panels[new_idx]);
        let target = find_nearest_free_slot(
            &occupied,
            self.cols,
            self.rows,
            GridCellRect {
                col: 0,
                row: 0,
                col_span: pref_c,
                row_span: pref_r,
            },
        );

        if let Some(gr) = target {
            let (nx, ny, nw, nh) = self.cell_rect(gr.col, gr.row, gr.col_span, gr.row_span);
            panels[new_idx].x = nx;
            panels[new_idx].y = ny;
            panels[new_idx].width = nw;
            panels[new_idx].height = nh;
            return vec![(new_panel_id.to_string(), nx, ny, nw, nh)];
        }

        // Grid is tight -> run full collision resolution keeping everyone visible with adapted sizes!
        self.resolve_collisions(panels, Some(new_panel_id))
    }

    /// Packs all panels cleanly onto non-overlapping grid cells, automatically adapting sizes
    /// so every panel fits comfortably inside the grid!
    pub fn auto_pack_panels(&self, panels: &mut [PanelConfig]) {
        let mut occupied = vec![vec![false; self.cols]; self.rows];
        let total_cells = self.cols * self.rows;
        let tight = panels.len() * 2 > total_cells;

        let mut order: Vec<usize> = (0..panels.len()).collect();
        order.sort_by_key(|&i| match panels[i].kind {
            PanelKind::IconContainer | PanelKind::FolderPortal => 0,
            _ => 1,
        });

        for idx in order {
            let (mut cs, mut rs) = self.preferred_span(&panels[idx]);
            if tight {
                cs = cs.min(2).max(1);
                rs = 1;
            }

            let mut placed = find_free_slot_rtl(&occupied, self.cols, self.rows, cs, rs);

            while placed.is_none() && (cs > 1 || rs > 1) {
                if rs > 1 {
                    rs -= 1;
                } else if cs > 1 {
                    cs -= 1;
                }
                placed = find_free_slot_rtl(&occupied, self.cols, self.rows, cs, rs);
            }

            let (col, row) = placed.unwrap_or((0, 0));
            mark_occupied(
                &mut occupied,
                GridCellRect {
                    col,
                    row,
                    col_span: cs,
                    row_span: rs,
                },
                true,
            );

            let (x, y, w, h) = self.cell_rect(col, row, cs, rs);
            panels[idx].x = x;
            panels[idx].y = y;
            panels[idx].width = w;
            panels[idx].height = h;
            panels[idx].collapsed = false;
        }
    }
}

fn is_slot_free(occupied: &[Vec<bool>], rect: GridCellRect, cols: usize, rows: usize) -> bool {
    if rect.col_span == 0 || rect.row_span == 0 || rect.right() > cols || rect.bottom() > rows {
        return false;
    }
    for r in rect.row..rect.bottom() {
        for c in rect.col..rect.right() {
            if occupied[r][c] {
                return false;
            }
        }
    }
    true
}

fn mark_occupied(occupied: &mut [Vec<bool>], rect: GridCellRect, val: bool) {
    let rows = occupied.len();
    let cols = if rows > 0 { occupied[0].len() } else { 0 };
    for r in rect.row..rect.bottom().min(rows) {
        for c in rect.col..rect.right().min(cols) {
            occupied[r][c] = val;
        }
    }
}

/// Tries squeezing `other` along whichever edge `blocker` pushed into it
/// (e.g. expanding a window rightward trims the neighbor's left side cleanly!).
fn try_squeeze_from_overlap(
    other: GridCellRect,
    blocker: GridCellRect,
    occupied: &[Vec<bool>],
    cols: usize,
    rows: usize,
) -> Option<GridCellRect> {
    let mut candidates: Vec<GridCellRect> = Vec::new();

    // Blocker pushed in from left -> trim other's left side (other shrinks rightward)
    if blocker.right() > other.col && blocker.right() < other.right() {
        candidates.push(GridCellRect {
            col: blocker.right(),
            row: other.row,
            col_span: other.right() - blocker.right(),
            row_span: other.row_span,
        });
    }
    // Blocker pushed in from right -> trim other's right side (other shrinks leftward)
    if blocker.col > other.col && blocker.col < other.right() {
        candidates.push(GridCellRect {
            col: other.col,
            row: other.row,
            col_span: blocker.col - other.col,
            row_span: other.row_span,
        });
    }
    // Blocker pushed in from top -> trim other's top side (other shrinks downward)
    if blocker.bottom() > other.row && blocker.bottom() < other.bottom() {
        candidates.push(GridCellRect {
            col: other.col,
            row: blocker.bottom(),
            col_span: other.col_span,
            row_span: other.bottom() - blocker.bottom(),
        });
    }
    // Blocker pushed in from bottom -> trim other's bottom side (other shrinks upward)
    if blocker.row > other.row && blocker.row < other.bottom() {
        candidates.push(GridCellRect {
            col: other.col,
            row: other.row,
            col_span: other.col_span,
            row_span: blocker.row - other.row,
        });
    }

    // Prefer the valid candidate that retains the largest area!
    candidates
        .into_iter()
        .filter(|c| is_slot_free(occupied, *c, cols, rows))
        .max_by_key(|c| c.col_span * c.row_span)
}

fn find_nearest_free_slot(
    occupied: &[Vec<bool>],
    cols: usize,
    rows: usize,
    desired: GridCellRect,
) -> Option<GridCellRect> {
    let mut cs = desired.col_span.clamp(1, cols);
    let mut rs = desired.row_span.clamp(1, rows);

    loop {
        let mut best: Option<(usize, GridCellRect)> = None;
        for r in 0..=(rows - rs) {
            for c in 0..=(cols - cs) {
                let cand = GridCellRect {
                    col: c,
                    row: r,
                    col_span: cs,
                    row_span: rs,
                };
                if is_slot_free(occupied, cand, cols, rows) {
                    let dist = c.abs_diff(desired.col) + r.abs_diff(desired.row);
                    if best.map(|(bd, _)| dist < bd).unwrap_or(true) {
                        best = Some((dist, cand));
                    }
                }
            }
        }
        if let Some((_, rect)) = best {
            return Some(rect);
        }
        if cs == 1 && rs == 1 {
            return None;
        }
        if cs >= rs && cs > 1 {
            cs -= 1;
        } else if rs > 1 {
            rs -= 1;
        } else {
            cs -= 1;
        }
    }
}

fn steal_one_cell_from_largest(
    occupied: &mut [Vec<bool>],
    placed: &mut [Option<GridCellRect>],
    anchor_idx: Option<usize>,
    cols: usize,
    rows: usize,
) -> Option<GridCellRect> {
    let mut best_idx: Option<usize> = None;
    let mut best_area = 1usize;

    for (i, rect_opt) in placed.iter().enumerate() {
        if Some(i) == anchor_idx {
            continue;
        }
        if let Some(r) = rect_opt {
            let area = r.col_span * r.row_span;
            if area > best_area {
                best_area = area;
                best_idx = Some(i);
            }
        }
    }

    let donor_idx = best_idx?;
    let donor = placed[donor_idx]?;
    mark_occupied(occupied, donor, false);

    let (shrunk, freed) = if donor.col_span >= donor.row_span && donor.col_span > 1 {
        let s = GridCellRect {
            col_span: donor.col_span - 1,
            ..donor
        };
        let f = GridCellRect {
            col: s.right(),
            row: donor.row,
            col_span: 1,
            row_span: 1,
        };
        (s, f)
    } else if donor.row_span > 1 {
        let s = GridCellRect {
            row_span: donor.row_span - 1,
            ..donor
        };
        let f = GridCellRect {
            col: donor.col,
            row: s.bottom(),
            col_span: 1,
            row_span: 1,
        };
        (s, f)
    } else {
        mark_occupied(occupied, donor, true);
        return None;
    };

    mark_occupied(occupied, shrunk, true);
    placed[donor_idx] = Some(shrunk);

    if is_slot_free(occupied, freed, cols, rows) {
        Some(freed)
    } else {
        None
    }
}

fn find_free_slot_rtl(
    occupied: &[Vec<bool>],
    cols: usize,
    rows: usize,
    cs: usize,
    rs: usize,
) -> Option<(usize, usize)> {
    if cs > cols || rs > rows {
        return None;
    }
    for col in (0..=(cols - cs)).rev() {
        for row in 0..=(rows - rs) {
            let cand = GridCellRect {
                col,
                row,
                col_span: cs,
                row_span: rs,
            };
            if is_slot_free(occupied, cand, cols, rows) {
                return Some((col, row));
            }
        }
    }
    None
}
