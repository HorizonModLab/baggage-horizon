mod cargo;
mod clicks;
mod model;
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType, Command,
    CommandSource, Compound, EntityInteractEvent, EntityJoinLevelEvent, EntityRef, EntityUuid,
    Flow, Hand, Holder, Hooks, HostSide, HostTransaction, Identifier, InteractionResult, ItemPart,
    ItemPlace, ItemResource, ItemStack, LevelRef, LevelTickPostEvent, OnItemUseFirstEvent,
    PlayerRef, RegisterCommandsEvent, RegisterEntityRenderersEvent, Registrar, RegistrationContext,
    RunModCommandEvent, ServerHost, SpawnReason, Tag, Text,
};
const ID: &str = "baggage_horizon";
const KIND: &str = "baggage_horizon:porter";
const TOKEN: &str = "baggage_horizon:carrier";
const ERROR: &str = "Не удалось изменить привязку багажа.";
const HELP: &str = "ПКМ сундуком по земле — вызвать. ПКМ по спутнику — открыть. Shift + ПКМ — упаковать. /baggage call — вернуть отставшего.";
#[derive(Default)]
struct Mod {
    menus: clicks::Menus,
    gesture: std::sync::Mutex<clicks::Gesture>,
}
struct Carrier;
const fn uuid_key(name: &'static str, copy_on_death: bool) -> AttachmentType<u128> {
    AttachmentType {
        namespace: ID,
        name,
        default: || 0,
        codec: Some(AttachmentCodec {
            encode: |id| {
                Ok([
                    ("hi".into(), Tag::Long((id >> 64) as i64)),
                    ("lo".into(), Tag::Long(*id as i64)),
                ]
                .into())
            },
            decode: |data: &Compound| match (data.get(&"hi".into()), data.get(&"lo".into())) {
                (Some(Tag::Long(hi)), Some(Tag::Long(lo))) => {
                    Ok(((*hi as u128) << 64) | *lo as u64 as u128)
                }
                _ => Err(AttachmentError::Decode),
            },
        }),
        copy_on_death,
        sync: false,
    }
}

pub(crate) static COMPANION: AttachmentType<u128> = uuid_key("companion_uuid", true);
static OWNER: AttachmentType<u128> = uuid_key("owner_uuid", false);
fn destination(host: &dyn ServerHost, level: LevelRef, at: [i32; 3]) -> Option<[f64; 3]> {
    let [min_x, min_z, max_x, max_z] = level.world_border(host)?;
    for dy in [0, 1, -1] {
        for [dx, dz] in [
            [1, 0],
            [-1, 0],
            [0, 1],
            [0, -1],
            [1, 1],
            [1, -1],
            [-1, 1],
            [-1, -1],
            [2, 0],
            [-2, 0],
            [0, 2],
            [0, -2],
        ] {
            let [x, y, z] = [at[0] + dx, at[1] + dy, at[2] + dz];
            let [cx, cy, cz] = [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5];
            if cx - 0.42 < min_x || cx + 0.42 > max_x || cz - 0.42 < min_z || cz + 0.42 > max_z {
                continue;
            }
            if ![y, y + 1].into_iter().all(|h| {
                level.block(host, [x, h, z]).is_some_and(|b| {
                    matches!(
                        b.id(host).as_str(),
                        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                    )
                })
            }) {
                continue;
            }
            let Some(floor) = level.block(host, [x, y - 1, z]) else {
                continue;
            };
            if matches!(
                floor.id(host).as_str(),
                "minecraft:magma_block"
                    | "minecraft:cactus"
                    | "minecraft:campfire"
                    | "minecraft:soul_campfire"
                    | "minecraft:powder_snow"
            ) {
                continue;
            }
            if level.has_collisions(
                host,
                [cx - 0.1, cy - 0.01, cz - 0.1, cx + 0.1, cy, cz + 0.1],
            ) == Some(true)
                && level.has_collisions(
                    host,
                    [cx - 0.42, cy, cz - 0.42, cx + 0.42, cy + 1.95, cz + 0.42],
                ) == Some(false)
                && level
                    .entities_in(
                        host,
                        [cx - 0.42, cy, cz - 0.42],
                        [cx + 0.42, cy + 1.95, cz + 0.42],
                    )
                    .is_some_and(|entities| {
                        entities
                            .into_iter()
                            .all(|other| host.item_entity(other).is_some())
                    })
            {
                return Some([cx, cy, cz]);
            }
        }
    }
    None
}
fn active(h: &mut dyn ServerHost, e: EntityRef) -> Option<PlayerRef> {
    let id = OWNER.get_existing(h, Holder::Entity(e.id())).ok()??;
    let p = h.player(id)?;
    let bound = COMPANION.get_existing(h, Holder::Player(id)).ok()??;
    (e.uuid(h) == Some(bound)
        && e.level(h) == p.entity().level(h)
        && p.is_spectator(h) == Some(false))
    .then_some(p)
}
fn call(
    h: &mut dyn ServerHost,
    p: PlayerRef,
    item: Option<&ItemStack>,
) -> Result<(), &'static str> {
    if p.is_spectator(h) != Some(false) {
        return Err(ERROR);
    }
    let holder = Holder::Player(p.uuid());
    let bound = COMPANION.get_existing(h, holder).map_err(|_| ERROR)?;
    if bound.is_none() && item.is_none() {
        return Err("Сначала поставь походный сундук.");
    }
    let level = p.entity().level(h).ok_or(ERROR)?;
    let at = p.entity().block_position(h).ok_or(ERROR)?;
    let pos = destination(h, level, at).ok_or("Освободи ровную площадку рядом с собой.")?;
    if let Some(old) = bound.and_then(|id| h.entity_by_uuid(EntityUuid(id)))
        && active(h, old) == Some(p)
    {
        return old.teleport_to(h, pos, None).then_some(()).ok_or(ERROR);
    }
    let e = level
        .spawn_mob(h, KIND, pos, SpawnReason::Command)
        .ok_or(ERROR)?;
    let result = h.transaction(|h, tx| {
        if bound.is_none() && p.is_creative(h) != Some(true) {
            let place = ItemPlace::PlayerHand {
                player: p.uuid(),
                hand: Hand::Main,
            };
            if place.extract(h, tx, &ItemResource::of(item.ok_or(ERROR)?), 1) != 1 {
                return Err(ERROR);
            }
        }
        let uuid = e.uuid(h).ok_or(ERROR)?;
        OWNER
            .set(h, Holder::Entity(e.id()), p.uuid())
            .map_err(|_| ERROR)?;
        COMPANION.set(h, holder, uuid).map_err(|_| ERROR)
    });
    if result.is_err() {
        e.discard(h);
    } else {
        e.play_sound(h, "minecraft:block.chest.open", 0.7, 1.4);
    }
    result
}
fn fold(h: &mut dyn ServerHost, p: PlayerRef, e: EntityRef) -> Result<(), &'static str> {
    let key = h
        .item_key(&Identifier::parse(TOKEN).map_err(|_| ERROR)?)
        .ok_or(ERROR)?;
    h.transaction(|h, _| {
        let id = COMPANION
            .remove(h, Holder::Player(p.uuid()))
            .map_err(|_| ERROR)?;
        if id.is_none() || id != e.uuid(h) {
            return Err(ERROR);
        }
        if p.is_creative(h) != Some(true) {
            p.give_stack(h, ItemStack::of(key)).map_err(|_| ERROR)?;
        }
        Ok(())
    })?;
    e.play_sound(h, "minecraft:block.chest.close", 0.7, 1.3);
    e.discard(h);
    Ok(())
}
#[mod_api::horizon_part]
impl ItemPart for Carrier {
    fn on_item_use_first(
        &self,
        h: &mut dyn ServerHost,
        e: &mut OnItemUseFirstEvent<'_>,
    ) -> Option<InteractionResult> {
        let p = h.player(e.click.player)?;
        if e.click.hand != Hand::Main || p.may_build(h) != Some(true) {
            return Some(InteractionResult::Fail);
        }
        if let Err(msg) = call(h, p, Some(e.stack)) {
            let _ = p.tell(h, Text::literal(msg));
            return Some(InteractionResult::Fail);
        }
        Some(InteractionResult::SuccessServer)
    }
}
fn step(h: &mut dyn ServerHost, e: EntityRef, id: u128) {
    let Some(p) = h.player(id) else {
        // Cargo is saved on the player, who may no longer be loaded.
        // Leave the binding intact for automatic recall on login.
        e.discard(h);
        return;
    };
    let Some(mob) = h.mob(e) else { return };
    if let Ok(bound) = COMPANION.get_existing(h, Holder::Player(id))
        && let Some(uuid) = e.uuid(h)
        && bound != Some(uuid)
    {
        e.discard(h);
        return;
    }
    if active(h, e) != Some(p) {
        mob.stop(h);
        return;
    }
    let Some(to) = p.entity().position(h) else {
        return;
    };
    let Some(d) = e.distance_to_sqr(h, to) else {
        return;
    };
    if d > 256. {
        if let Some(level) = e.level(h)
            && let Some(at) = p.entity().block_position(h)
            && let Some(pos) = destination(h, level, at)
        {
            e.teleport_to(h, pos, None);
        }
        return;
    }
    if p.container_menu(h)
        .and_then(|m| m.kind(h))
        .flatten()
        .as_deref()
        == Some("baggage_horizon:cargo")
    {
        mob.stop(h);
        return;
    }
    if let Some(target) = cargo::collect(h, p, e, to, d <= 64.) {
        mob.move_to(h, target, 1.18);
    } else if d > 6.25 {
        mob.move_to(h, to, 1.18);
    } else if d < 2.25 {
        mob.stop(h);
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        cargo::register(r);
        let item = r.item_key(TOKEN);
        r.item_part(item, Carrier);
    }
    fn register_entity_renderers(
        &self,
        _: &RegistrationContext,
        e: &mut RegisterEntityRenderersEvent<'_>,
    ) {
        e.renderers
            .register(KIND.into(), std::sync::Arc::new(model::Porter));
    }
    fn entity_join_level(
        &self,
        h: &mut dyn ServerHost,
        event: &mut EntityJoinLevelEvent<'_>,
    ) -> Flow {
        if event.kind == KIND
            && let Some(e) = h.entity(event.entity)
            && let Some(mob) = h.mob(e)
        {
            for goal in mob.goals(h).unwrap_or_default() {
                if goal.id != "float" {
                    let _ = mob.remove_goal(h, goal.id);
                }
            }
            mob.set_persistence_required(h);
            mob.set_can_float(h, true);
            // Also migrate companions saved with the old invulnerability flag.
            e.set_invulnerable(h, false);
        }
        Flow::Continue
    }
    fn screen_mouse_button_pressed_pre(
        &self,
        h: &dyn mod_api::ClientHost,
        e: &mut mod_api::ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if e.screen.menu == Some(cargo::MENU) {
            self.gesture
                .lock()
                .unwrap()
                .press(h, e.button == 0 && e.modifiers & 7 == 0);
        }
        Flow::Continue
    }
    fn screen_mouse_button_released_pre(
        &self,
        h: &dyn mod_api::ClientHost,
        e: &mut mod_api::ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        if e.screen.menu == Some(cargo::MENU) && e.button == 0 {
            self.gesture.lock().unwrap().release(h);
        }
        Flow::Continue
    }
    fn screen_closing(&self, _: &dyn mod_api::ClientHost, e: &mut mod_api::ScreenClosingEvent<'_>) {
        if e.screen.menu == Some(cargo::MENU) {
            *self.gesture.lock().unwrap() = Default::default();
        }
    }
    fn client_tick_post(
        &self,
        h: &mut dyn mod_api::ClientHost,
        _: &mut mod_api::ClientTickPostEvent,
    ) {
        let pending = self.gesture.lock().unwrap().ready(h);
        if let Some((menu, slot)) = pending {
            menu.click(
                h,
                &[mod_api::MenuClick::Pickup {
                    slot: Some(slot),
                    button: mod_api::MouseButton::Left,
                }],
            );
        }
    }
    fn loot_drops(&self, h: &mut dyn ServerHost, event: &mut mod_api::LootDropsEvent<'_>) {
        // A use (e.g. shearing), folding, leaving the level and chunk unload
        // are not deaths. The game scatters these stacks at the death origin.
        if event.context.damage_source.is_some()
            && !event.context.used
            && event.context.block.is_none()
            && let Some((id, KIND)) = event.context.entity
            && let Some(e) = h.entity(id)
            && let Some((owner, items)) = cargo::spill(h, e)
        {
            event.drops.extend(items);
            self.menus.died(h, owner);
        }
    }
    fn menu_clicked(&self, h: &mut dyn ServerHost, e: &mut mod_api::MenuClickedEvent) {
        self.menus.click(h, e)
    }
    fn menu_closed(&self, _: &mut dyn ServerHost, e: &mut mod_api::MenuClosedEvent) {
        self.menus.close(e.uuid, e.window)
    }
    fn player_logged_out(&self, _: &mut dyn ServerHost, e: &mut mod_api::PlayerLoggedOutEvent<'_>) {
        self.menus.leave(e.player)
    }
    fn level_tick_post(&self, host: HostSide, e: &mut LevelTickPostEvent) {
        let HostSide::Server(h) = host else { return };
        self.menus.open_pending(h, e.level);
        let Some(t) = e.level.game_time(h) else {
            return;
        };
        if t % 10 != 0 {
            return;
        }
        self.menus.refresh(h, e.level);
        let mut present = std::collections::BTreeSet::new();
        if let Ok(batch) = h.query(&OWNER) {
            for row in batch.iter().flatten() {
                if let AttachmentHolder::Entity(mob) = row.holder
                    && mob.level(h) == Some(e.level)
                {
                    if let Some(uuid) = mob.uuid(h) {
                        present.insert(uuid);
                    }
                    step(h, mob, *row.value);
                }
            }
        }
        // A porter left in an unloaded chunk cannot run step(). Check the
        // player side as well, scoped to this level. A replaced UUID cannot
        // access or drop cargo when its old chunk is loaded again.
        if t % 40 == 0 {
            for p in h.players().server_players() {
                if p.entity().level(h) == Some(e.level)
                    && let Ok(Some(bound)) = COMPANION.get_existing(h, Holder::Player(p.uuid()))
                    && !present.contains(&bound)
                    && h.entity_by_uuid(EntityUuid(bound)).is_none()
                    && h.living(p.entity()).and_then(|l| l.alive(h)) == Some(true)
                {
                    let _ = call(h, p, None);
                }
            }
        }
    }
    fn entity_interact(
        &self,
        host: HostSide,
        event: &mut EntityInteractEvent<'_>,
    ) -> Option<InteractionResult> {
        if event.kind != KIND {
            return None;
        }
        if let HostSide::Server(h) = host
            && event.hand == Hand::Main
            && let Some(p) = h.players().acting_player()
            && let Some(e) = h.entity(event.entity as u32)
        {
            let result = if active(h, e) != Some(p) {
                Err("Это чужой или уже упакованный багаж.")
            } else if p.is_secondary_use_active(h) == Some(true) {
                fold(h, p, e)
            } else {
                self.menus.request(p, e);
                Ok(())
            };
            if let Err(msg) = result {
                let _ = p.action_bar(h, Text::literal(msg));
            }
        }
        Some(InteractionResult::SuccessServer)
    }
    fn register_commands(&self, _: &mut dyn ServerHost, e: &mut RegisterCommandsEvent<'_>) {
        for name in ["baggage", "baggage call"] {
            e.commands.push(Command::new(name));
        }
    }
    fn run_mod_command(&self, h: &mut dyn ServerHost, e: &mut RunModCommandEvent<'_>) -> Flow {
        let path = &e.command.literals;
        if path.first().is_none_or(|s| s != "baggage") {
            return Flow::Continue;
        }
        if let CommandSource::Player { player, .. } = e.source {
            let msg = if path.len() == 1 {
                HELP
            } else {
                call(h, *player, None).map_or_else(|s| s, |_| "Багаж рядом.")
            };
            let _ = player.tell(h, Text::literal(msg));
        }
        Flow::Cancel
    }
}
