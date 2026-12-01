use super::*;
use twz_shared::{
    BuildingType, DeployedState, EntityOwnership, Health, ItemBuildingInstance, ItemBuildingType,
    ItemType, PlayerRole, ProductionState, TownTerritory, WallCommand, WallError, WorldPoint,
    WALL_RULES,
};

fn within(player: &Player, x: f32, y: f32, radius: u32) -> bool {
    (player.x - x).powi(2) + (player.y - y).powi(2) <= (radius as f32).powi(2)
}

impl World {
    pub(super) fn handle_wall(
        &mut self,
        id: ClientId,
        command: WallCommand,
        now: u64,
    ) -> Result<(), WallError> {
        let player = self.players.get(&id).ok_or(WallError::InactiveGame)?;
        let identity = &player.game.identity;
        let role = identity.role.ok_or(WallError::NotMayor)?;
        let eligible = match &command {
            WallCommand::CollectWall { .. } => {
                ItemType::Wall.definition().pickup_roles.contains(&role)
            }
            WallCommand::DeployWall { .. } => role == PlayerRole::Mayor,
        };
        if !eligible {
            return Err(WallError::NotMayor);
        }
        let town = self
            .towns
            .iter()
            .find(|town| {
                town.mayor_player_id == identity.game_id
                    && identity.town_id.as_deref() == Some(town.id.as_str())
                    && !self.ended_games.contains(&identity.game_id)
            })
            .ok_or(WallError::InactiveGame)?;
        if player.hp <= 0 {
            return Err(WallError::NotAlive);
        }
        if player.transferring || player.economy_pending {
            return Err(WallError::Busy);
        }
        let territory = TownTerritory::for_town(town);
        if !territory.contains_point(player.x, player.y) {
            return Err(WallError::OutsideTerritory);
        }
        if !self.durable_buildings.contains_key(&identity.game_id) {
            return Err(WallError::AuthorityUnavailable);
        }
        let ownership = EntityOwnership {
            game_id: identity.game_id,
            town_id: identity.town_id.clone(),
            owner_player_id: Some(id),
        };
        match command {
            WallCommand::CollectWall {
                factory_id,
                item_id,
                ..
            } => {
                let factory = self
                    .buildings
                    .buildings
                    .get(&factory_id)
                    .ok_or(WallError::OutputUnavailable)?;
                if factory.building_type != BuildingType::WallFactory {
                    return Err(WallError::OutputUnavailable);
                }
                if !factory.ownership.as_ref().is_some_and(|owner| {
                    owner.game_id == ownership.game_id && owner.town_id == ownership.town_id
                }) {
                    return Err(WallError::NotOwned);
                }
                let Some(ProductionState::OutputReady { item }) = &factory.production else {
                    return Err(WallError::OutputUnavailable);
                };
                if item.id != item_id {
                    return Err(WallError::OutputUnavailable);
                }
                let offset = factory
                    .building_type
                    .definition()
                    .production
                    .unwrap()
                    .pickup_offset_px;
                let x = factory.origin_tile.x as f32 * TILE_PX + offset.x as f32;
                let y = factory.origin_tile.y as f32 * TILE_PX + offset.y as f32;
                if !within(player, x, y, WALL_RULES.pickup_radius_px) {
                    return Err(WallError::OutOfReach);
                }
                let slot = player
                    .game
                    .inventory
                    .slots
                    .iter()
                    .position(Option::is_none)
                    .ok_or(WallError::InventoryFull)?;
                let mut item = item.clone();
                item.ownership = ownership;
                self.players.get_mut(&id).unwrap().game.inventory.slots[slot] = Some(item);
                self.buildings.restart_factory(factory_id, now);
            }
            WallCommand::DeployWall {
                slot,
                item_id,
                origin_tile,
                ..
            } => {
                let item = player
                    .game
                    .inventory
                    .slots
                    .get(slot)
                    .and_then(Option::as_ref)
                    .ok_or(WallError::InvalidSlot)?;
                if item.id != item_id
                    || item.item_type != ItemType::Wall
                    || item.ownership != ownership
                {
                    return Err(WallError::InvalidSlot);
                }
                let kind = ItemBuildingType::Wall;
                let definition = kind.definition();
                let geometry = definition.geometry.unwrap();
                if !territory.contains_footprint(origin_tile, geometry.footprint_tiles) {
                    return Err(WallError::OutsideTerritory);
                }
                let collider = geometry.collider(origin_tile);
                if !within(
                    player,
                    collider.x + collider.width / 2.0,
                    collider.y + collider.height / 2.0,
                    WALL_RULES.placement_radius_px,
                ) {
                    return Err(WallError::OutOfReach);
                }
                if self.players.values().any(|other| {
                    other.hp > 0
                        && economy::circle_intersects(collider, other.x, other.y, PLAYER_RADIUS)
                }) {
                    return Err(WallError::PlayerObstruction);
                }
                self.buildings.insert_wall(
                    ItemBuildingInstance {
                        id: item.id,
                        item_building_type: kind,
                        ownership,
                        position: WorldPoint {
                            x: origin_tile.x as f32 * TILE_PX,
                            y: origin_tile.y as f32 * TILE_PX,
                        },
                        angle_radians: 0.0,
                        health: Health {
                            current: definition.max_health,
                            maximum: definition.max_health,
                        },
                        behavior: DeployedState::Wall,
                    },
                    origin_tile,
                    |x, y| matches!(terrain_at_tile(x, y), Tile::Ground),
                )?;
                self.players.get_mut(&id).unwrap().game.inventory.slots[slot] = None;
            }
        }
        Ok(())
    }
}
