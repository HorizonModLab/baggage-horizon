//! The native window is a display. Only the player's saved attachment owns
//! the cargo. A click edits it and the player/cursor in one transaction.
use super::{
    active,
    cargo::{self, Cargo, MENU, N, limit},
};
use mod_api::{
    EntityRef, Host, HostTransaction, ItemPlace, ItemResource, ItemStack, LevelRef,
    MenuClickedEvent, PlayerRef, ServerHost, Text,
};
use std::collections::BTreeMap;
use std::sync::Mutex;

// A vanilla empty-cursor press already takes the stack. For a single
// press-drag-release over a different slot, submit only the placement.
// Gestures starting with a carried stack stay on the native QuickCraft path.
#[derive(Default)]
pub(super) struct Gesture {
    pressed: Option<(mod_api::MenuRef, usize, ItemStack)>,
    pending: Option<(mod_api::MenuRef, usize, ItemStack)>,
    wait: u8,
}
impl Gesture {
    pub fn press(&mut self, h: &dyn mod_api::ClientHost, plain: bool) {
        *self = Self::default();
        if plain
            && let Some(m) = h.screen_menu()
            && m.carried(h) == Some(None)
            && let Some(i) = m.hovered_slot(h)
            && let Some(s) = m.slot(h, i).flatten()
        {
            self.pressed = Some((m, i, s))
        }
    }
    pub fn release(&mut self, h: &dyn mod_api::ClientHost) {
        if let Some((m, i, s)) = self.pressed.take()
            && h.screen_menu() == Some(m)
            && let Some(j) = m.hovered_slot(h)
            && i != j
            && j < END
        {
            self.wait = 10;
            self.pending = Some((m, j, s))
        }
    }
    pub fn ready(&mut self, h: &dyn mod_api::ClientHost) -> Option<(mod_api::MenuRef, usize)> {
        let (menu, dst, stack) = self.pending.take()?;
        if h.screen_menu() != Some(menu) {
            return None;
        }
        match confirm(menu.carried(h)?, &stack, &mut self.wait) {
            Decision::Send => Some((menu, dst)),
            Decision::Wait => {
                self.pending = Some((menu, dst, stack));
                None
            }
            Decision::Cancel => None,
        }
    }
}

// The hub may echo the old empty cursor before the authoritative pick arrives.
// Wait only for that intermediate state. Never retry a sent placement.
#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Wait,
    Send,
    Cancel,
}
fn confirm(cursor: Slot, wanted: &ItemStack, ticks: &mut u8) -> Decision {
    match cursor {
        Some(s) if &s == wanted => Decision::Send,
        None if *ticks > 1 => {
            *ticks -= 1;
            Decision::Wait
        }
        _ => Decision::Cancel,
    }
}
type Slot = Option<ItemStack>;
const END: usize = N + 36;
#[derive(Default)]
pub(super) struct Menus {
    pending: Mutex<BTreeMap<u128, EntityRef>>,
    windows: Mutex<BTreeMap<u128, Window>>,
}
struct Window {
    id: i32,
    porter: EntityRef,
    drag: Option<Drag>,
}
#[derive(Default)]
struct Drag {
    right: bool,
    slots: Vec<usize>,
}
fn reachable(h: &mut dyn ServerHost, uuid: u128, e: EntityRef) -> Option<PlayerRef> {
    let p = active(h, e)?;
    (p.uuid() == uuid && e.distance_to_sqr(h, p.entity().position(h)?)? <= 64.).then_some(p)
}
impl Menus {
    // At interaction time the acting player's inventory is swapped out of
    // the connection record. Send full contents once the turn has ended.
    pub fn request(&self, p: PlayerRef, e: EntityRef) {
        self.pending.lock().unwrap().insert(p.uuid(), e);
    }
    pub fn open_pending(&self, h: &mut dyn ServerHost, level: LevelRef) {
        let pending = std::mem::take(&mut *self.pending.lock().unwrap());
        for (uuid, e) in pending {
            let Some(current) = e.level(h) else { continue };
            if current != level {
                self.pending.lock().unwrap().entry(uuid).or_insert(e);
                continue;
            }
            let Some(p) = reachable(h, uuid, e) else {
                continue;
            };
            match cargo::open(h, p, e) {
                Ok(id) => {
                    self.windows.lock().unwrap().insert(
                        uuid,
                        Window {
                            id,
                            porter: e,
                            drag: None,
                        },
                    );
                }
                Err(msg) => {
                    let _ = p.action_bar(h, Text::literal(msg));
                }
            }
        }
    }
    // External item handlers can change the stored cargo without a menu click.
    // Copy handles before calling the host, whose close hook also takes this lock.
    pub fn refresh(&self, h: &mut dyn ServerHost, level: LevelRef) {
        let viewers: Vec<_> = self
            .windows
            .lock()
            .unwrap()
            .iter()
            .map(|(&uuid, w)| (uuid, w.id, w.porter))
            .collect();
        for (uuid, id, porter) in viewers {
            if porter.level(h).is_some_and(|l| l != level) {
                continue;
            }
            let Some(menu) = h.menu(uuid, id) else {
                self.close(uuid, id);
                continue;
            };
            if menu.kind(h).flatten().as_deref() != Some(MENU) {
                self.close(uuid, id);
                continue;
            }
            if reachable(h, uuid, porter).is_none() {
                h.close_menu(uuid);
                continue;
            }
            let Some(items) = Cargo(uuid).snapshot(h) else {
                h.close_menu(uuid);
                continue;
            };
            if (0..N).any(|i| menu.slot(h, i).as_ref() != Some(&items[i]))
                && h.menu_set_items(uuid, id, items).is_err()
            {
                h.close_menu(uuid);
            }
        }
    }
    pub fn died(&self, h: &mut dyn ServerHost, uuid: u128) {
        self.pending.lock().unwrap().remove(&uuid);
        let window = self.windows.lock().unwrap().remove(&uuid);
        if let Some(w) = window
            && let Some(menu) = h.menu(uuid, w.id)
            && menu.kind(h).flatten().as_deref() == Some(MENU)
        {
            h.close_menu(uuid);
        }
    }
    pub fn leave(&self, uuid: u128) {
        self.pending.lock().unwrap().remove(&uuid);
        self.windows.lock().unwrap().remove(&uuid);
    }
    pub fn close(&self, uuid: u128, id: i32) {
        self.windows
            .lock()
            .unwrap()
            .retain(|&key, w| key != uuid || w.id != id);
    }
    pub fn click(&self, h: &mut dyn ServerHost, e: &MenuClickedEvent) {
        let Some(menu) = h.menu(e.uuid, e.window) else {
            return;
        };
        if menu.kind(h).flatten().as_deref() != Some(MENU) {
            return;
        }
        let (porter, action) = {
            let mut windows = self.windows.lock().unwrap();
            let Some(w) = windows.get_mut(&e.uuid).filter(|w| w.id == e.window) else {
                return;
            };
            (w.porter, decode(&mut w.drag, e.mode, e.button, e.slot))
        };
        if reachable(h, e.uuid, porter).is_none() {
            h.close_menu(e.uuid);
            return;
        }
        let Some(action) = action else { return };
        let cargo = Cargo(e.uuid);
        let Some(mut before) = cargo.snapshot(h) else {
            h.close_menu(e.uuid);
            return;
        };
        let stale = (0..N).any(|i| menu.slot(h, i).as_ref() != Some(&before[i]));
        if stale {
            let _ = h.menu_set_items(e.uuid, e.window, before);
            return;
        }
        for i in N..END {
            let Some(slot) = menu.slot(h, i) else { return };
            before.push(slot);
        }
        let Some(held) = menu.carried(h) else { return };
        before.push(held);
        let mut after = before.clone();
        plan(h, &mut after, action);
        if after == before {
            return;
        }
        let result = h.transaction(|h, tx| {
            for i in N..=END {
                if before[i] == after[i] {
                    continue;
                }
                let place = if i == END {
                    menu.cursor()
                } else {
                    ItemPlace::MenuSlot { menu, slot: i }
                };
                if place.stack(h) != before[i] {
                    return Err(());
                }
                if let Some(s) = &before[i]
                    && place.extract(h, tx, &ItemResource::of(s), s.count()) != s.count()
                {
                    return Err(());
                }
                if let Some(s) = &after[i]
                    && place.insert(h, tx, &ItemResource::of(s), s.count()) != s.count()
                {
                    return Err(());
                }
            }
            if before[..N] != after[..N] {
                cargo.replace(h, &after[..N]).ok_or(())?;
            }
            Ok(())
        });
        let mut shown = if result.is_ok() { after } else { before };
        shown.truncate(N);
        if h.menu_set_items(e.uuid, e.window, shown).is_err() {
            h.close_menu(e.uuid)
        }
    }
}
enum Action {
    Pick(usize, bool),
    Quick(usize),
    Swap(usize, usize),
    Spread(Drag),
    Gather(bool),
}
fn decode(drag: &mut Option<Drag>, mode: i32, button: i32, slot: i32) -> Option<Action> {
    let at = usize::try_from(slot).ok().filter(|&i| i < END);
    if mode != 5 {
        *drag = None
    }
    match (mode, button) {
        (0, 0 | 1) => Some(Action::Pick(at?, button == 1)),
        (1, 0 | 1) => Some(Action::Quick(at?)),
        (2, 0..=8) => Some(Action::Swap(at?, N + 27 + button as usize)),
        (6, 0 | 1) => Some(Action::Gather(button == 1)),
        (5, 0 | 4) => {
            *drag = Some(Drag {
                right: button == 4,
                slots: vec![],
            });
            None
        }
        (5, 1 | 5) => {
            let d = drag.as_mut()?;
            if d.right != (button == 5) || at.is_none() {
                *drag = None
            } else if !d.slots.contains(&at?) {
                d.slots.push(at?)
            }
            None
        }
        (5, 2 | 6) => drag
            .take()
            .filter(|d| d.right == (button == 6))
            .map(Action::Spread),
        _ => {
            *drag = None;
            None
        }
    }
}
fn room(h: &dyn Host, slot: &Slot, r: &ItemResource) -> u32 {
    match slot {
        Some(s) if !r.matches(s) => 0,
        _ => limit(h, r).saturating_sub(slot.as_ref().map_or(0, ItemStack::count)),
    }
}
fn move_items(h: &dyn Host, v: &mut [Slot], from: usize, to: usize, count: u32) {
    if from == to {
        return;
    }
    let Some(s) = &v[from] else { return };
    let r = ItemResource::of(s);
    let n = room(h, &v[to], &r).min(count).min(s.count());
    if n == 0 {
        return;
    }
    let left = s.count() - n;
    let Some(target) = r.to_stack(n + v[to].as_ref().map_or(0, ItemStack::count)) else {
        return;
    };
    v[from] = if left == 0 {
        None
    } else {
        let Some(rest) = r.to_stack(left) else { return };
        Some(rest)
    };
    v[to] = Some(target);
}
// v is cargo, main inventory, hotbar, then the cursor.
fn plan(h: &dyn Host, v: &mut [Slot], a: Action) {
    match a {
        Action::Pick(i, right) => {
            if let Some(s) = &v[END] {
                if v[i]
                    .as_ref()
                    .is_some_and(|t| !ItemResource::of(s).matches(t))
                {
                    v.swap(i, END)
                } else {
                    move_items(h, v, END, i, if right { 1 } else { u32::MAX })
                }
            } else if let Some(s) = &v[i] {
                let n = if right {
                    s.count().div_ceil(2)
                } else {
                    s.count()
                };
                move_items(h, v, i, END, n);
            }
        }
        Action::Swap(i, j) => v.swap(i, j),
        Action::Quick(i) => {
            let targets: Vec<_> = if i < N {
                (N..END).rev().collect()
            } else {
                (0..N).collect()
            };
            for empty in [false, true] {
                for &j in &targets {
                    if v[i].is_none() {
                        return;
                    }
                    if v[j].is_none() == empty {
                        move_items(h, v, i, j, u32::MAX)
                    }
                }
            }
        }
        Action::Spread(mut d) => {
            let Some(s) = &v[END] else { return };
            let r = ItemResource::of(s);
            d.slots.retain(|&i| room(h, &v[i], &r) > 0);
            let Some(each) = s.count().checked_div(d.slots.len() as u32) else {
                return;
            };
            for i in d.slots {
                move_items(h, v, END, i, if d.right { 1 } else { each })
            }
        }
        Action::Gather(reverse) => {
            if v[END].is_none() {
                return;
            }
            let resource = ItemResource::of(v[END].as_ref().unwrap());
            let cap = limit(h, &resource);
            for full in [false, true] {
                for j in 0..END {
                    let i = if reverse { END - 1 - j } else { j };
                    if v[i].as_ref().is_some_and(|s| (s.count() >= cap) == full) {
                        move_items(h, v, i, END, u32::MAX);
                        if room(h, &v[END], &resource) == 0 {
                            return;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{Identifier, Tag, prelude::ItemsHost, testing::FakeHost};
    fn world() -> (FakeHost, ItemStack, ItemStack) {
        let mut h = FakeHost::new();
        let ids = ["minecraft:apple", "minecraft:shears"].map(|v| Identifier::parse(v).unwrap());
        h.registries.resolve_items(ids.clone()).unwrap();
        h.registries
            .item_component("minecraft:apple", "minecraft:max_stack_size", Tag::Int(64))
            .item_component("minecraft:shears", "minecraft:max_stack_size", Tag::Int(1))
            .item_component("minecraft:shears", "minecraft:max_damage", Tag::Int(60));
        let [apple, tool] = ids.map(|id| ItemStack::of(h.item_key(&id).unwrap()));
        h.join(7, 42);
        (h, apple, tool)
    }
    #[test]
    fn drag_waits_for_server_and_does_not_place_other_items() {
        let (_, apple, tool) = world();
        let mut ticks = 10;
        assert_eq!(confirm(None, &apple, &mut ticks), Decision::Wait);
        assert_eq!(confirm(Some(tool), &apple, &mut ticks), Decision::Cancel);
        assert_eq!(
            confirm(Some(apple.clone()), &apple, &mut ticks),
            Decision::Send
        );
        for _ in 0..8 {
            assert_eq!(confirm(None, &apple, &mut ticks), Decision::Wait);
        }
        assert_eq!(confirm(None, &apple, &mut ticks), Decision::Cancel);
    }
    #[test]
    fn gathering_consolidates_partial_slots_first() {
        let (h, a, _) = world();
        for reverse in [false, true] {
            let mut v = vec![None; END + 1];
            v[0] = ItemStack::new(a.item(), 64);
            v[1] = ItemStack::new(a.item(), 2);
            v[END] = ItemStack::new(a.item(), 62);
            plan(&h, &mut v, Action::Gather(reverse));
            assert_eq!((count(&v[0]), count(&v[1]), count(&v[END])), (64, 0, 64));
        }
    }
    fn count(v: &Slot) -> u32 {
        v.as_ref().map_or(0, ItemStack::count)
    }
    #[test]
    fn move_split_swap_reopen() {
        let (mut h, mut a, mut tool) = world();
        tool.set_damage(17);
        a.set_count(13).unwrap();
        let mut slots = vec![None; END + 1];
        slots[N] = Some(a);
        slots[END - 1] = Some(tool.clone());
        for action in [
            Action::Pick(N, true),
            Action::Pick(26, true),
            Action::Pick(0, false),
            Action::Swap(26, END - 1),
        ] {
            plan(&h, &mut slots, action);
        }
        assert_eq!(
            [
                count(&slots[N]),
                count(&slots[0]),
                count(&slots[END - 1]),
                count(&slots[END])
            ],
            [6, 6, 1, 0]
        );
        Cargo(7).replace(&mut h, &slots[..N]).unwrap();
        assert_eq!(Cargo(7).snapshot(&mut h).unwrap()[26], Some(tool));
    }
    #[test]
    fn quick_move_prefers_partial_and_respects_limits() {
        let (h, mut a, _) = world();
        let mut slots = vec![None; END + 1];
        a.set_count(61).unwrap();
        slots[26] = Some(a.clone());
        slots[N] = Some(a);
        plan(&h, &mut slots, Action::Quick(N));
        assert_eq!(
            [count(&slots[26]), count(&slots[0]), count(&slots[N])],
            [64, 58, 0]
        );
        plan(&h, &mut slots, Action::Quick(0));
        assert_eq!(count(&slots[END - 1]), 58);
    }
    #[test]
    fn drag_across_both_inventories() {
        let (h, mut a, tool) = world();
        a.set_count(17).unwrap();
        for (start, each) in [(0, 5), (4, 1)] {
            let mut slots = vec![None; END + 1];
            slots[END] = Some(a.clone());
            slots[2] = Some(tool.clone());
            let mut drag = None;
            assert!(decode(&mut drag, 5, start, -999).is_none());
            for i in [0, 1, 1, 2, N as i32] {
                assert!(decode(&mut drag, 5, start + 1, i).is_none());
            }
            plan(
                &h,
                &mut slots,
                decode(&mut drag, 5, start + 2, -999).unwrap(),
            );
            assert_eq!(count(&slots[END]), 17 - 3 * each);
            assert_eq!(slots[2], Some(tool.clone()));
            for i in [0, 1, N] {
                assert_eq!(count(&slots[i]), each)
            }
            assert!(decode(&mut drag, 5, start + 2, -999).is_none());
        }
    }
    #[test]
    fn reject_invalid_click_and_cancel_interrupted_drag() {
        let mut d = None;
        for (mode, button, i) in [
            (0, 0, -999),
            (1, 0, 63),
            (2, 9, 0),
            (5, 0, -999),
            (5, 1, 99),
            (5, 2, -999),
            (5, 6, -999),
        ] {
            assert!(decode(&mut d, mode, button, i).is_none());
        }
    }
    #[test]
    fn mixed_actions_conserve_items() {
        let (h, mut a, tool) = world();
        a.set_count(40).unwrap();
        let mut slots = vec![None; END + 1];
        slots[0] = Some(a);
        slots[1] = Some(tool.clone());
        for i in 0..800 {
            let j = i % END;
            plan(
                &h,
                &mut slots,
                match i % 5 {
                    0 => Action::Pick(j, i % 2 == 0),
                    1 => Action::Swap(j, END - 1),
                    2 => Action::Spread(Drag {
                        right: true,
                        slots: vec![j, (j + 1) % END],
                    }),
                    3 => Action::Quick(j),
                    _ => Action::Gather(i % 2 == 1),
                },
            );
            assert_eq!(slots.iter().map(count).sum::<u32>(), 41);
            assert_eq!(slots.iter().flatten().filter(|s| **s == tool).count(), 1);
        }
    }
}
