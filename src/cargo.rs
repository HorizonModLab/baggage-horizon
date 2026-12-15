//! An entity is only a way to reach the owner's one saved inventory.
//! Both the menu and the scavenger update the same journalled attachment.
use super::{ID, KIND, active};
use mod_api::{
    AttachmentCodec, AttachmentType, ClientHost, Compound, ENTITY_ITEMS, EntityRef, Holder, Host,
    HostTransaction, ItemPlace, ItemResource, ItemStack, MenuPart, MenuReplace, MenuScreenEvent,
    PlayerRef, Registrar, ResourceHandler, Screen, ServerHost, Tag, Text, Transaction,
};
pub(super) const N: usize = 27;
pub(super) const MENU: &str = "baggage_horizon:cargo";
static STORE: AttachmentType<Compound> = AttachmentType {
    namespace: ID,
    name: "contents",
    default: Compound::new,
    copy_on_death: true,
    sync: false,
    codec: Some(AttachmentCodec {
        encode: |v| Ok(v.clone()),
        decode: |v| Ok(v.clone()),
    }),
};
struct Grid;
fn layout() -> Screen {
    Screen {
        width: 176.,
        height: 166.,
        inventory_x: 8.,
        inventory_y: 84.,
        slots: (0..N)
            .map(|i| Some([8. + 18. * (i % 9) as f32, 18. + 18. * (i / 9) as f32]))
            .collect(),
        ..Default::default()
    }
}
#[mod_api::horizon_part]
impl MenuPart for Grid {
    fn menu_screen(&self, _: &dyn ClientHost, _: &mut MenuScreenEvent<'_>) -> Option<Screen> {
        Some(layout())
    }
}
pub fn register(r: &mut dyn Registrar) {
    r.menu_part(MENU, Grid);
    r.entity_capability_before_game(&ENTITY_ITEMS, KIND, |h, e, ()| {
        let p = active(h, e)?;
        Some(Box::new(Cargo(p.uuid())))
    });
}
pub fn open(h: &mut dyn ServerHost, p: PlayerRef, e: EntityRef) -> Result<i32, &'static str> {
    let error = "Не удалось открыть багаж.";
    let items = Cargo(p.uuid())
        .snapshot(h)
        .ok_or("Не удалось прочитать содержимое багажа.")?;
    let key = h
        .menu_keys()
        .into_iter()
        .find(|&k| k.id(h) == MENU)
        .ok_or(error)?;
    let w = p
        .open_mod_menu(
            h,
            key,
            Text::literal("Багаж"),
            Vec::new(),
            None,
            MenuReplace::CloseFirst,
        )
        .ok()
        .flatten()
        .ok_or(error)?;
    if h.menu_set_items(p.uuid(), w, items).is_err() {
        h.close_menu(p.uuid());
        return Err(error);
    }
    e.play_sound(h, "minecraft:block.chest.open", 0.6, 1.3);
    Ok(w)
}
#[derive(Clone, Copy)]
pub(super) struct Cargo(pub u128);
pub(super) fn limit(h: &dyn Host, r: &ItemResource) -> u32 {
    if let Some(Tag::Int(n)) = r
        .as_stack()
        .components()
        .and_then(|c| c.as_nbt().get(&"minecraft:max_stack_size".into()))
    {
        return (*n).clamp(1, 99) as u32;
    }
    h.max_stack_size(r.item()).unwrap_or(1).clamp(1, 99)
}
fn read(h: &dyn Host, d: &Compound, i: usize) -> Result<Option<ItemStack>, ()> {
    if i >= N {
        return Err(());
    }
    match d.get(&i.to_string().as_str().into()) {
        None => Ok(None),
        Some(Tag::Compound(nbt)) => ItemStack::from_nbt(h, nbt).map(Some).ok_or(()),
        _ => Err(()),
    }
}
fn write(h: &dyn Host, d: &mut Compound, i: usize, s: Option<ItemStack>) -> Option<()> {
    let k = i.to_string().as_str().into();
    if let Some(s) = s {
        d.insert(k, Tag::Compound(s.to_nbt(h)?));
    } else {
        d.remove(&k);
    }
    Some(())
}
impl Cargo {
    pub(super) fn snapshot(self, h: &mut dyn ServerHost) -> Option<Vec<Option<ItemStack>>> {
        let d = self.data(h)?;
        (0..N).map(|i| read(h, &d, i).ok()).collect()
    }
    pub(super) fn replace(self, h: &mut dyn ServerHost, items: &[Option<ItemStack>]) -> Option<()> {
        let mut d = self.data(h)?;
        for (i, s) in items.iter().enumerate() {
            write(h, &mut d, i, s.clone())?;
        }
        self.save(h, d)
    }
    fn data(self, h: &mut dyn ServerHost) -> Option<Compound> {
        let root = STORE
            .get_existing(h, Holder::Player(self.0))
            .ok()?
            .unwrap_or_default();
        match root.get(&format!("{:032x}", self.0).as_str().into()) {
            Some(Tag::Compound(d)) => Some(d.clone()),
            None => Some(Compound::new()),
            _ => None,
        }
    }
    fn save(self, h: &mut dyn ServerHost, d: Compound) -> Option<()> {
        let holder = Holder::Player(self.0);
        let mut root = STORE.get_existing(h, holder).ok()?.unwrap_or_default();
        root.insert(format!("{:032x}", self.0).as_str().into(), Tag::Compound(d));
        STORE.set(h, holder, root).ok()
    }
    fn slot(self, h: &mut dyn ServerHost, i: usize) -> Option<ItemStack> {
        let d = self.data(h)?;
        read(h, &d, i).ok().flatten()
    }
    fn edit(
        self,
        h: &mut dyn ServerHost,
        i: usize,
        r: &ItemResource,
        n: u32,
        take: bool,
    ) -> Option<u32> {
        let mut d = self.data(h)?;
        let current = read(h, &d, i).ok()?;
        if current.as_ref().is_some_and(|s| !r.matches(s)) {
            return None;
        }
        let count = current.as_ref().map_or(0, ItemStack::count);
        let moved = n.min(if take {
            count
        } else {
            limit(h, r).saturating_sub(count)
        });
        if moved == 0 {
            return None;
        }
        let left = if take { count - moved } else { count + moved };
        let next = if left == 0 {
            None
        } else {
            Some(r.to_stack(left)?)
        };
        write(h, &mut d, i, next)?;
        self.save(h, d)?;
        Some(moved)
    }
}
impl ResourceHandler<ItemResource> for Cargo {
    fn size(&self, _: &mut dyn ServerHost) -> usize {
        N
    }
    fn resource(&self, h: &mut dyn ServerHost, i: usize) -> Option<ItemResource> {
        self.slot(h, i).as_ref().map(ItemResource::of)
    }
    fn amount(&self, h: &mut dyn ServerHost, i: usize) -> u32 {
        self.slot(h, i).as_ref().map_or(0, ItemStack::count)
    }
    fn capacity(&self, h: &mut dyn ServerHost, i: usize, r: &ItemResource) -> u32 {
        if i < N { limit(h, r) } else { 0 }
    }
    fn insert(
        &self,
        h: &mut dyn ServerHost,
        _: &Transaction,
        i: usize,
        r: &ItemResource,
        n: u32,
    ) -> u32 {
        self.edit(h, i, r, n, false).unwrap_or(0)
    }
    fn extract(
        &self,
        h: &mut dyn ServerHost,
        _: &Transaction,
        i: usize,
        r: &ItemResource,
        n: u32,
    ) -> u32 {
        self.edit(h, i, r, n, true).unwrap_or(0)
    }
}
fn pack(h: &dyn Host, d: &mut Compound, s: &ItemStack) -> Option<u32> {
    let r = ItemResource::of(s);
    let cap = limit(h, &r);
    let mut remaining = s.count();
    for empty in [false, true] {
        for i in 0..N {
            let existing = read(h, d, i).ok()?;
            if existing.is_none() != empty || existing.as_ref().is_some_and(|v| !r.matches(v)) {
                continue;
            }
            let count = existing.as_ref().map_or(0, ItemStack::count);
            let n = remaining.min(cap.saturating_sub(count));
            if n > 0 {
                write(h, d, i, Some(r.to_stack(count + n)?))?;
                remaining -= n;
                if remaining == 0 {
                    return Some(s.count());
                }
            }
        }
    }
    Some(s.count() - remaining)
}
// Only the active UUID can empty the inventory. Snapshot every slot first so
// a missing item definition cannot silently erase the rest of the cargo.
pub fn spill(h: &mut dyn ServerHost, e: EntityRef) -> Option<(u128, Vec<ItemStack>)> {
    let owner = super::OWNER
        .get_existing(h, Holder::Entity(e.id()))
        .ok()??;
    let holder = Holder::Player(owner);
    let uuid = e.uuid(h)?;
    if super::COMPANION.get_existing(h, holder).ok()?? != uuid {
        return None;
    }
    let cargo = Cargo(owner);
    let items = cargo.snapshot(h)?;
    h.transaction(|h, _| {
        if super::COMPANION.remove(h, holder).map_err(|_| ())? != Some(uuid) {
            return Err(());
        }
        cargo.save(h, Compound::new()).ok_or(())
    })
    .ok()?;
    Some((owner, items.into_iter().flatten().collect()))
}

fn available(delay: Option<i32>, target: Option<u128>, owner: u128) -> bool {
    delay.is_some_and(|d| d <= 0) && target.is_none_or(|id| id == owner)
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

// Look further than the pickup box, but only detour while near the owner.
// A rotating scan prevents a pile of protected or incompatible stacks from
// permanently hiding the next eligible drop.
pub fn collect(
    h: &mut dyn ServerHost,
    p: PlayerRef,
    e: EntityRef,
    owner: [f64; 3],
    seek: bool,
) -> Option<[f64; 3]> {
    let level = e.level(h)?;
    let pos = e.position(h)?;
    let [x, y, z] = pos;
    let radius = if seek { 6. } else { 2. };
    let list = level.entities_in(
        h,
        [x - radius, y - 2., z - radius],
        [x + radius, y + 2., z + radius],
    )?;
    if list.is_empty() {
        return None;
    }
    let start =
        ((level.game_time(h).unwrap_or_default() / 10) as usize).wrapping_mul(32) % list.len();
    let cargo = Cargo(p.uuid());
    let mut picked = 0;
    let mut food = false;
    let mut nearest = None;
    let mut best = 36.;
    for &id in list[start..].iter().chain(&list[..start]).take(32) {
        let Some(drop) = h.item_entity(id) else {
            continue;
        };
        if !available(drop.pickup_delay(h), drop.target(h), p.uuid()) {
            continue;
        }
        let Some(at) = id.position(h) else { continue };
        let near = (x - at[0]).abs() <= 2. && (z - at[2]).abs() <= 2. && (y - at[1]).abs() <= 2.;
        let d = distance(pos, at);
        if !near && (!seek || d >= best || distance(owner, at) > 64.) {
            continue;
        }
        let Some(s) = drop.stack(h) else { continue };
        if s.item().id(h) == super::TOKEN
            || level.line_of_sight(h, [x, y + 0.45, z], [at[0], at[1] + 0.12, at[2]]) != Some(true)
        {
            continue;
        }
        let mut data = cargo.data(h)?;
        let n = pack(h, &mut data, &s)?;
        if n == 0 {
            continue;
        }
        if !near {
            best = d;
            nearest = Some(at);
            continue;
        }
        let place = ItemPlace::ItemEntity { id: id.id() };
        if h.transaction(|h, tx| {
            if place.extract(h, tx, &ItemResource::of(&s), n) != n {
                return Err(());
            }
            cargo.save(h, data).ok_or(())
        })
        .is_ok()
        {
            picked += 1;
            food |= h
                .item_default_component(s.item(), "minecraft:food")
                .is_some();
            if picked == 8 {
                break;
            }
        }
    }
    if picked > 0 {
        // One bite per batch, even when several stacks land together.
        e.play_sound(
            h,
            "minecraft:entity.generic.eat",
            0.65,
            if food { 1.15 } else { 0.82 },
        );
        e.play_sound(
            h,
            "minecraft:block.chest.close",
            if food { 0.22 } else { 0.48 },
            1.65,
        );
        return None;
    }
    nearest
}
#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{Identifier, prelude::ItemsHost, testing::FakeHost};
    fn world() -> FakeHost {
        let mut h = FakeHost::new();
        h.registries
            .resolve_items(
                ["minecraft:apple", "minecraft:shears"].map(|s| Identifier::parse(s).unwrap()),
            )
            .unwrap();
        h.registries
            .item_component("minecraft:shears", "minecraft:max_stack_size", Tag::Int(1))
            .item_component("minecraft:shears", "minecraft:max_damage", Tag::Int(60))
            .item_component("minecraft:apple", "minecraft:max_stack_size", Tag::Int(64));
        h.join(7, 42);
        h.join(9, 43);
        h
    }
    fn item(h: &FakeHost, id: &str, count: u32) -> ItemStack {
        ItemStack::new(h.item_key(&Identifier::parse(id).unwrap()).unwrap(), count).unwrap()
    }
    #[test]
    fn layout_has_all_slots() {
        let s = layout();
        assert_eq!(s.slots.len(), 27);
        for p in s.slots {
            let [x, y] = p.unwrap();
            assert!(x >= 0. && x + 16. <= s.width && y >= 0. && y + 16. < s.inventory_y);
        }
    }
    #[test]
    fn abort_is_atomic() {
        let mut h = world();
        let r = ItemResource::of(&item(&h, "minecraft:apple", 3));
        let result = h.transaction(|h, t| {
            assert_eq!(Cargo(7).insert(h, t, 26, &r, 3), 3);
            assert_eq!(Cargo(7).amount(h, 26), 3);
            Err::<(), ()>(())
        });
        assert!(result.is_err());
        assert_eq!(Cargo(7).amount(&mut h, 26), 0);
    }
    #[test]
    fn isolation_and_count() {
        let mut h = world();
        let c = Cargo(7);
        let a = ItemResource::of(&item(&h, "minecraft:apple", 1));
        let b = ItemResource::of(&item(&h, "minecraft:shears", 1));
        h.transaction(|h, t| {
            assert_eq!(c.insert(h, t, 27, &a, 1), 0);
            assert_eq!(c.insert(h, t, 26, &a, 68), 64);
            assert_eq!(c.extract(h, t, 26, &b, 10), 0);
            assert_eq!(c.insert(h, t, 26, &b, 1), 0);
            assert_eq!(c.insert(h, t, 25, &b, 9), 1);
            assert_eq!(c.extract(h, t, 26, &a, 9), 9);
            Ok::<(), ()>(())
        })
        .unwrap();
        assert_eq!(c.amount(&mut h, 26), 55);
        assert_eq!(Cargo(9).amount(&mut h, 26), 0);
    }
    #[test]
    fn pickup_prefers_partial_even_in_last_slot() {
        let h = world();
        let mut d = Compound::new();
        let a = item(&h, "minecraft:apple", 63);
        write(&h, &mut d, 26, Some(a.clone())).unwrap();
        assert_eq!(pack(&h, &mut d, &a), Some(63));
        assert_eq!(read(&h, &d, 26).unwrap().unwrap().count(), 64);
        assert_eq!(read(&h, &d, 0).unwrap().unwrap().count(), 62);
    }
    #[test]
    fn limited_and_full() {
        let h = world();
        let mut d = Compound::new();
        let a = item(&h, "minecraft:apple", 64);
        for i in 0..N - 1 {
            write(&h, &mut d, i, Some(a.clone())).unwrap();
        }
        write(&h, &mut d, 26, Some(item(&h, "minecraft:apple", 59))).unwrap();
        assert_eq!(pack(&h, &mut d, &a), Some(5));
        assert_eq!(pack(&h, &mut d, &a), Some(0));
    }
    #[test]
    fn damaged_tool_round_trip() {
        let h = world();
        let mut d = Compound::new();
        let mut tool = item(&h, "minecraft:shears", 1);
        tool.set_damage(32);
        write(&h, &mut d, 26, Some(tool.clone())).unwrap();
        let codec = STORE.codec.as_ref().unwrap();
        let serialized = (codec.encode)(&d).unwrap();
        let d = (codec.decode)(&serialized).unwrap();
        assert_eq!(read(&h, &d, 26), Ok(Some(tool)));
    }
    #[test]
    fn broken_slot_is_never_replaced() {
        let mut h = world();
        let hole = Compound::from([("0".into(), Tag::Int(0))]);
        Cargo(7).save(&mut h, hole.clone()).unwrap();
        let a = item(&h, "minecraft:apple", 1);
        assert_eq!(
            Cargo(7).edit(&mut h, 0, &ItemResource::of(&a), 1, false),
            None
        );
        assert_eq!(Cargo(7).data(&mut h), Some(hole));
    }
    #[test]
    fn only_ready_public_or_owner_drops_are_eligible() {
        assert!(available(Some(0), None, 7));
        assert!(available(Some(-1), Some(7), 7));
        assert!(!available(Some(0), Some(9), 7));
        assert!(!available(Some(10), None, 7));
        assert!(!available(Some(32767), None, 7));
        assert!(!available(None, None, 7));
    }

    #[test]
    fn death_empties_only_the_active_porter_once() {
        use mod_api::prelude::EntitiesHost;
        let mut h = world();
        for id in [54, 55] {
            h.level.entity(id, KIND);
            crate::OWNER
                .set(&mut h as &mut dyn ServerHost, Holder::Entity(id), 7)
                .unwrap();
        }
        crate::COMPANION
            .set(&mut h as &mut dyn ServerHost, Holder::Player(7), 55)
            .unwrap();
        let stale = h.entity(54).unwrap();
        let active = h.entity(55).unwrap();
        let mut tool = item(&h, "minecraft:shears", 1);
        tool.set_damage(32);
        let mut slots = vec![Some(item(&h, "minecraft:apple", 64)); N];
        slots[26] = Some(tool);
        Cargo(7).replace(&mut h, &slots).unwrap();
        Cargo(9).replace(&mut h, &slots).unwrap();
        assert_eq!(spill(&mut h, stale), None);
        let mut ctx = mod_api::LootDrops::from(mod_api::__private::built::LootDrops {
            table: "",
            dimension: "minecraft:overworld",
            origin: [1., 64., 1.],
            block: None,
            entity: Some((active.id(), KIND)),
            player: None,
            damage_source: None,
            weapon: None,
            tool: None,
            explosion: None,
            used: false,
        });
        let mut dropped = vec![];
        let porter = crate::Mod::default();
        mod_api::Hooks::loot_drops(
            &porter,
            &mut h,
            &mut mod_api::LootDropsEvent {
                context: &ctx,
                drops: &mut dropped,
            },
        );
        assert!(dropped.is_empty());
        ctx.damage_source = Some(mod_api::HurtSource {
            damage_type: "minecraft:fall",
            causing: 0,
            direct: 0,
            position: None,
        });
        mod_api::Hooks::loot_drops(
            &porter,
            &mut h,
            &mut mod_api::LootDropsEvent {
                context: &ctx,
                drops: &mut dropped,
            },
        );
        assert_eq!(dropped, slots.iter().flatten().cloned().collect::<Vec<_>>());
        assert_eq!(spill(&mut h, active), None);
        assert_eq!(
            crate::COMPANION.get_existing(&mut h as &mut dyn ServerHost, Holder::Player(7)),
            Ok(None)
        );
        assert_eq!(Cargo(7).snapshot(&mut h), Some(vec![None; N]));
        assert_eq!(Cargo(9).snapshot(&mut h), Some(slots));
    }

    #[test]
    fn ids_survive_sign_bit() {
        for key in [&super::super::OWNER, &super::super::COMPANION] {
            let codec = key.codec.as_ref().unwrap();
            for id in [1, 1 << 127, u128::MAX, 0xa7_9876_5498_0123_6789] {
                assert_eq!((codec.decode)(&(codec.encode)(&id).unwrap()).unwrap(), id);
            }
        }
    }
}
