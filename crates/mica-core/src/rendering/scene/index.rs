use super::{Damage, DamageSet, RECT};
// Balanced bounds over consecutive paint commands. Unlike a y-sorted list,
// this also handles horizontal layouts and overlapping or reordered slots.
// A block is small enough to scan and keeps the index below 8 bytes per leaf.
pub(super) const BLOCK: usize = 8;
#[derive(Default)]
pub(super) struct BoundsIndex(Vec<RECT>);
impl BoundsIndex {
    pub(super) fn build<T>(&mut self, items: &[T], bounds: impl Fn(&T) -> RECT) {
        if items.len() <= BLOCK {
            return;
        }
        let base = items.len().div_ceil(BLOCK).next_power_of_two();
        self.0.resize(2 * base, RECT::default());
        for (slot, block) in self.0[base..].iter_mut().zip(items.chunks(BLOCK)) {
            *slot = block
                .iter()
                .map(&bounds)
                .fold(RECT::default(), crate::damage::union);
        }
        for i in (1..base).rev() {
            self.0[i] = crate::damage::union(self.0[i * 2], self.0[i * 2 + 1]);
        }
    }
    /// Visit candidate blocks in paint order. Interruption is useful when
    /// the first matching one-shot painter already rules out replay.
    pub(super) fn query<T>(
        &self,
        items: &[T],
        clip: &DamageSet,
        mut visit: impl FnMut(&[T]) -> bool,
    ) -> bool {
        if self.0.is_empty() {
            return visit(items);
        }
        self.visit(1, clip, &mut |start| {
            visit(&items[start..items.len().min(start + BLOCK)])
        })
    }
    fn visit(&self, i: usize, clip: &DamageSet, visit: &mut impl FnMut(usize) -> bool) -> bool {
        let area = self.0[i];
        if area.left >= area.right
            || area.top >= area.bottom
            || !Damage::Area(area).intersects(*clip)
        {
            return false;
        }
        let base = self.0.len() / 2;
        if i >= base {
            visit((i - base) * BLOCK)
        } else {
            self.visit(i * 2, clip, visit) || self.visit(i * 2 + 1, clip, visit)
        }
    }
}
