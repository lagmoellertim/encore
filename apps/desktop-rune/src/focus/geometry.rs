//! 1:1 Rust port of `apps/desktop/src/focus/geometry.ts` — 2D spatial navigation scoring.

use crate::input::Direction;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusRect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl FocusRect {
    pub fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }

    pub fn cx(self) -> f32 {
        (self.left + self.right) * 0.5
    }

    pub fn cy(self) -> f32 {
        (self.top + self.bottom) * 0.5
    }
}

#[derive(Debug, Clone)]
pub struct FocusCandidate {
    pub id: String,
    pub rect: FocusRect,
    pub region_id: Option<String>,
    pub disabled: bool,
}

/// Lower score = better candidate; `f32::INFINITY` if not in the requested direction.
/// Exact scoring constants from `apps/desktop/src/focus/geometry.ts`.
pub fn score_candidate(current: FocusRect, candidate: FocusRect, direction: Direction) -> f32 {
    let (primary_gap, ortho_gap, ortho_center_diff) = match direction {
        Direction::Right => {
            if candidate.cx() <= current.cx() + 1.0 || candidate.left < current.left + 2.0 {
                return f32::INFINITY;
            }
            let dx = candidate.cx() - current.cx();
            let dy = (candidate.cy() - current.cy()).abs();
            if dx > 0.0 && dy > dx * 4.0 {
                return f32::INFINITY;
            }
            let pg = if candidate.left >= current.right {
                candidate.left - current.right
            } else {
                (candidate.cx() - current.cx()).max(0.0) * 0.5
            };
            let overlap =
                (current.bottom.min(candidate.bottom) - current.top.max(candidate.top)).max(0.0);
            if overlap > 0.0 {
                (pg, 0.0, (current.cy() - candidate.cy()).abs() * 0.2)
            } else {
                let og = (current.top - candidate.bottom)
                    .abs()
                    .min((candidate.top - current.bottom).abs());
                (pg, og, (current.cy() - candidate.cy()).abs() * 0.5)
            }
        }
        Direction::Left => {
            if candidate.cx() >= current.cx() - 1.0 || candidate.right > current.right - 2.0 {
                return f32::INFINITY;
            }
            let dx = current.cx() - candidate.cx();
            let dy = (candidate.cy() - current.cy()).abs();
            if dx > 0.0 && dy > dx * 4.0 {
                return f32::INFINITY;
            }
            let pg = if current.left >= candidate.right {
                current.left - candidate.right
            } else {
                (current.cx() - candidate.cx()).max(0.0) * 0.5
            };
            let overlap =
                (current.bottom.min(candidate.bottom) - current.top.max(candidate.top)).max(0.0);
            if overlap > 0.0 {
                (pg, 0.0, (current.cy() - candidate.cy()).abs() * 0.2)
            } else {
                let og = (current.top - candidate.bottom)
                    .abs()
                    .min((candidate.top - current.bottom).abs());
                (pg, og, (current.cy() - candidate.cy()).abs() * 0.5)
            }
        }
        Direction::Down => {
            if candidate.cy() <= current.cy() + 1.0 || candidate.top < current.top + 2.0 {
                return f32::INFINITY;
            }
            let dy = candidate.cy() - current.cy();
            let dx = (candidate.cx() - current.cx()).abs();
            if dy > 0.0 && dx > dy * 4.0 {
                return f32::INFINITY;
            }
            let pg = if candidate.top >= current.bottom {
                candidate.top - current.bottom
            } else {
                (candidate.cy() - current.cy()).max(0.0) * 0.5
            };
            let overlap =
                (current.right.min(candidate.right) - current.left.max(candidate.left)).max(0.0);
            if overlap > 0.0 {
                (pg, 0.0, (current.cx() - candidate.cx()).abs() * 0.2)
            } else {
                let og = (current.left - candidate.right)
                    .abs()
                    .min((candidate.left - current.right).abs());
                (pg, og, (current.cx() - candidate.cx()).abs() * 0.5)
            }
        }
        Direction::Up => {
            if candidate.cy() >= current.cy() - 1.0 || candidate.bottom > current.bottom - 2.0 {
                return f32::INFINITY;
            }
            let dy = current.cy() - candidate.cy();
            let dx = (candidate.cx() - current.cx()).abs();
            if dy > 0.0 && dx > dy * 4.0 {
                return f32::INFINITY;
            }
            let pg = if current.top >= candidate.bottom {
                current.top - candidate.bottom
            } else {
                (current.cx() - candidate.cx()).max(0.0) * 0.5
            };
            let overlap =
                (current.right.min(candidate.right) - current.left.max(candidate.left)).max(0.0);
            if overlap > 0.0 {
                (pg, 0.0, (current.cx() - candidate.cx()).abs() * 0.2)
            } else {
                let og = (current.left - candidate.right)
                    .abs()
                    .min((candidate.left - current.right).abs());
                (pg, og, (current.cx() - candidate.cx()).abs() * 0.5)
            }
        }
    };
    primary_gap + ortho_gap * 2.5 + ortho_center_diff
}

pub fn find_next_focus<'a>(
    current: &'a FocusCandidate,
    all: &'a [FocusCandidate],
    direction: Direction,
    wrap_within_region: bool,
) -> Option<&'a FocusCandidate> {
    let cur_id = current.id.as_str();
    let cur_rect = current.rect;
    let pick_best =
        |iter: Box<dyn Iterator<Item = &'a FocusCandidate> + 'a>| -> Option<&'a FocusCandidate> {
            let mut best: Option<(&'a FocusCandidate, f32)> = None;
            for cand in iter {
                if cand.id == cur_id || cand.disabled {
                    continue;
                }
                let score = score_candidate(cur_rect, cand.rect, direction);
                if score < best.map(|(_, s)| s).unwrap_or(f32::INFINITY) {
                    best = Some((cand, score));
                }
            }
            best.map(|(c, _)| c)
        };

    if let Some(reg) = current.region_id.as_deref() {
        let in_reg = all
            .iter()
            .filter(move |c| c.region_id.as_deref() == Some(reg));
        if let Some(found) = pick_best(Box::new(in_reg)) {
            return Some(found);
        }
        if wrap_within_region {
            let mut reg_items: Vec<&FocusCandidate> = all
                .iter()
                .filter(|c| c.region_id.as_deref() == Some(reg) && !c.disabled)
                .collect();
            if !reg_items.is_empty() {
                reg_items.sort_by(|a, b| match direction {
                    Direction::Right => a.rect.left.total_cmp(&b.rect.left),
                    Direction::Left => b.rect.right.total_cmp(&a.rect.right),
                    Direction::Down => a.rect.top.total_cmp(&b.rect.top),
                    Direction::Up => b.rect.bottom.total_cmp(&a.rect.bottom),
                });
                return reg_items.first().copied();
            }
        }
    }

    pick_best(Box::new(all.iter()))
}

/// `nearestInDirection` (geometry.ts): the closest candidate wholly on that side. Up and down stay in the group they
/// start in; left and right cross groups. Falls back to the centre distance when nothing scores.
pub fn nearest_in_direction<T: Clone>(
    from: FocusRect,
    candidates: &[(T, FocusRect, &'static str)],
    direction: Direction,
    from_group: &str,
) -> Option<T> {
    let beyond = |r: &FocusRect| match direction {
        Direction::Right => r.left >= from.right - 1.0,
        Direction::Left => r.right <= from.left + 1.0,
        Direction::Down => r.top >= from.bottom - 1.0,
        Direction::Up => r.bottom <= from.top + 1.0,
    };
    let vertical = matches!(direction, Direction::Up | Direction::Down);
    let list: Vec<&(T, FocusRect, &'static str)> = candidates
        .iter()
        .filter(|c| beyond(&c.1) && !(vertical && c.2 != from_group))
        .collect();
    let mut best: Option<&T> = None;
    let mut best_score = f32::INFINITY;
    for c in &list {
        let s = score_candidate(from, c.1, direction);
        if s < best_score {
            best_score = s;
            best = Some(&c.0);
        }
    }
    if best.is_some() {
        return best.cloned();
    }
    let horizontal = !vertical;
    for c in &list {
        let r = c.1;
        let along = match direction {
            Direction::Right => r.cx() - from.cx(),
            Direction::Left => from.cx() - r.cx(),
            Direction::Down => r.cy() - from.cy(),
            Direction::Up => from.cy() - r.cy(),
        };
        if along <= 1.0 {
            continue;
        }
        let across = if horizontal {
            (r.cy() - from.cy()).abs()
        } else {
            (r.cx() - from.cx()).abs()
        };
        let s = along + across * 2.0;
        if s < best_score {
            best_score = s;
            best = Some(&c.0);
        }
    }
    best.cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, x: f32, y: f32, w: f32, h: f32, region: Option<&str>) -> FocusCandidate {
        FocusCandidate {
            id: id.into(),
            rect: FocusRect::from_xywh(x, y, w, h),
            region_id: region.map(str::to_string),
            disabled: false,
        }
    }

    #[test]
    fn prefers_aligned_neighbor_in_direction() {
        let items = vec![
            item("a", 0.0, 0.0, 100.0, 50.0, None),
            item("b", 120.0, 0.0, 100.0, 50.0, None),
            item("c", 120.0, 120.0, 100.0, 50.0, None),
            item("d", 0.0, 120.0, 100.0, 50.0, None),
        ];
        assert_eq!(
            find_next_focus(&items[0], &items, Direction::Right, false).map(|c| c.id.as_str()),
            Some("b")
        );
        assert_eq!(
            find_next_focus(&items[0], &items, Direction::Down, false).map(|c| c.id.as_str()),
            Some("d")
        );
        assert_eq!(
            find_next_focus(&items[1], &items, Direction::Left, false).map(|c| c.id.as_str()),
            Some("a")
        );
        assert_eq!(
            find_next_focus(&items[3], &items, Direction::Up, false).map(|c| c.id.as_str()),
            Some("a")
        );
    }

    #[test]
    fn skips_disabled_candidates_and_wraps_region() {
        let mut items = vec![
            item("a", 0.0, 0.0, 100.0, 50.0, Some("row")),
            item("b", 120.0, 0.0, 100.0, 50.0, Some("row")),
            item("c", 240.0, 0.0, 100.0, 50.0, Some("row")),
        ];
        items[1].disabled = true;
        assert_eq!(
            find_next_focus(&items[0], &items, Direction::Right, false).map(|c| c.id.as_str()),
            Some("c")
        );
        assert_eq!(
            find_next_focus(&items[2], &items, Direction::Right, true).map(|c| c.id.as_str()),
            Some("a")
        );
    }
}
