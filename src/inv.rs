//! Item stacks, the player's inventory and crafting.

use crate::content::{self, ingredient_matches, Recipe};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    /// 0 is empty (block 0 is air, never an item).
    pub id: u16,
    pub n: u8,
    /// Wear on tools and armor.
    pub dmg: u16,
}

impl Stack {
    pub const EMPTY: Stack = Stack { id: 0, n: 0, dmg: 0 };
    pub fn of(id: u16, n: u8) -> Stack {
        Stack { id, n, dmg: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.id == 0 || self.n == 0
    }
    pub fn max(&self) -> u8 {
        content::item(self.id).map_or(64, |d| d.stack)
    }
    /// Whether `o` can join this stack.
    pub fn joins(&self, o: &Stack) -> bool {
        !self.is_empty() && self.id == o.id && self.dmg == o.dmg && self.max() > 1
    }
}

pub const HOTBAR: usize = 9;
pub const SLOTS: usize = 36;

#[derive(Clone)]
pub struct Inv {
    pub slots: [Stack; SLOTS],
    /// Helmet, chest, legs, boots.
    pub armor: [Stack; 4],
}

impl Default for Inv {
    fn default() -> Inv {
        Inv { slots: [Stack::EMPTY; SLOTS], armor: [Stack::EMPTY; 4] }
    }
}

impl Inv {
    /// Adds as much of `s` as fits, hotbar first. Returns what is left.
    pub fn add(&mut self, mut s: Stack) -> Stack {
        if s.is_empty() {
            return Stack::EMPTY;
        }
        for slot in self.slots.iter_mut() {
            if slot.joins(&s) && slot.n < slot.max() {
                let room = slot.max() - slot.n;
                let k = room.min(s.n);
                slot.n += k;
                s.n -= k;
                if s.n == 0 {
                    return Stack::EMPTY;
                }
            }
        }
        for slot in self.slots.iter_mut() {
            if slot.is_empty() {
                let k = s.n.min(s.max());
                *slot = Stack { n: k, ..s };
                s.n -= k;
                if s.n == 0 {
                    return Stack::EMPTY;
                }
            }
        }
        s
    }

    /// How many items match an ingredient (groups included).
    pub fn count(&self, want: u16) -> u32 {
        self.slots.iter().filter(|s| !s.is_empty() && ingredient_matches(want, s.id)).map(|s| s.n as u32).sum()
    }

    pub fn count_id(&self, id: u16) -> u32 {
        self.slots.iter().filter(|s| s.id == id && !s.is_empty()).map(|s| s.n as u32).sum()
    }

    /// Removes `n` items matching `want`, backpack first. False (and nothing taken) if short.
    pub fn take(&mut self, want: u16, n: u32) -> bool {
        if self.count(want) < n {
            return false;
        }
        let mut left = n;
        for i in (0..SLOTS).rev() {
            let s = &mut self.slots[i];
            if left == 0 {
                break;
            }
            if !s.is_empty() && ingredient_matches(want, s.id) {
                let k = (s.n as u32).min(left);
                s.n -= k as u8;
                left -= k;
                if s.n == 0 {
                    *s = Stack::EMPTY;
                }
            }
        }
        true
    }

    /// How many times the recipe can be made from what is carried.
    pub fn craftable(&self, r: &Recipe) -> u32 {
        r.ins.iter().map(|(id, n)| self.count(*id) / *n as u32).min().unwrap_or(0)
    }

    /// Makes the recipe once if possible; the result goes into the inventory
    /// (what does not fit is returned to drop).
    pub fn craft(&mut self, r: &Recipe) -> Option<Stack> {
        if self.craftable(r) == 0 {
            return None;
        }
        let out = Stack::of(r.out, r.count);
        // Make sure the result fits once ingredients are gone; otherwise it is dropped.
        for (id, n) in r.ins {
            self.take(*id, *n as u32);
        }
        Some(self.add(out))
    }

    pub fn armor_points(&self) -> u32 {
        self.armor
            .iter()
            .filter_map(|s| match content::item(s.id).map(|d| d.kind) {
                Some(content::ItemKind::Armor { points, .. }) if !s.is_empty() => Some(points as u32),
                _ => None,
            })
            .sum()
    }

    pub fn is_full_set(&self, material: u16) -> bool {
        (0..4).all(|slot| self.armor[slot as usize].id == content::armor_id(material, slot) && !self.armor[slot as usize].is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{b, it, RECIPES};

    #[test]
    fn stacks_fill_then_spill() {
        let mut inv = Inv::default();
        assert!(inv.add(Stack::of(b::DIRT as u16, 60)).is_empty());
        assert!(inv.add(Stack::of(b::DIRT as u16, 10)).is_empty());
        assert_eq!(inv.slots[0].n, 64);
        assert_eq!(inv.slots[1].n, 6);
        assert_eq!(inv.count_id(b::DIRT as u16), 70);
    }

    #[test]
    fn planks_of_any_wood_make_sticks() {
        let mut inv = Inv::default();
        inv.add(Stack::of(b::PLANKS_BIRCH as u16, 1));
        inv.add(Stack::of(b::PLANKS_PINE as u16, 1));
        let sticks = RECIPES.iter().find(|r| r.out == it::STICK).unwrap();
        assert_eq!(inv.craftable(sticks), 1);
        inv.craft(sticks);
        assert_eq!(inv.count_id(it::STICK), 4);
        assert_eq!(inv.count(it::ANY_PLANKS), 0);
    }
}
