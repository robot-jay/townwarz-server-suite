import { isGeometry, isTilePoint, previewFootprint, TILE_SIZE, type BuildingCatalog, type EconomyState, type Preview, type TilePoint } from './construction';
import type { BuildingView, Geometry } from './domain';
import type { Snapshot } from './protocol';

export interface WallView { id: string; item_building_type: 'wall'; origin_tile: TilePoint; geometry: Geometry }
export type WallIntent =
  | { type: 'collect_wall'; factory_id: string; item_id: string }
  | { type: 'deploy_wall'; slot: number; item_id: string; origin_tile: TilePoint };
export interface WallReply { type: 'wall_result'; result: { request_id: string; error: string | null } }

const record = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);
export const isWallView = (v: unknown): v is WallView => record(v) && typeof v.id === 'string'
  && v.item_building_type === 'wall' && isTilePoint(v.origin_tile) && isGeometry(v.geometry);
export const isWallReply = (v: unknown): v is WallReply => record(v) && v.type === 'wall_result' && record(v.result)
  && typeof v.result.request_id === 'string' && (v.result.error === null || typeof v.result.error === 'string');

export const wallGeometry = (catalog: BuildingCatalog | null) =>
  catalog?.item_buildings?.find(d => d.item_building_type === 'wall')?.geometry ?? null;

export function factoryStatus(factory: BuildingView, snapshot: Snapshot, catalog: BuildingCatalog | null) {
  const recipe = catalog?.buildings.find(b => b.building_type === 'wall_factory')?.production;
  if (factory.building_type !== 'wall_factory' || !factory.production || !recipe?.duration_ms) return null;
  const x = factory.origin_tile.x * TILE_SIZE + recipe.pickup_offset_px.x;
  const y = factory.origin_tile.y * TILE_SIZE + recipe.pickup_offset_px.y;
  const me = snapshot.players.find(p => p[0] === snapshot.me);
  const ready = factory.production.state === 'output_ready';
  return {
    ready, x, y,
    itemId: factory.production.state === 'output_ready' ? factory.production.item.id : null,
    progress: factory.production.state === 'producing'
      ? Math.min(1, Math.max(0, 1 - (factory.production.ready_at_ms - snapshot.t) / recipe.duration_ms)) : 1,
    inReach: !!me && !!catalog?.wall_rules && Math.hypot(me[1] - x, me[2] - y) <= catalog.wall_rules.pickup_radius_px,
  };
}

export function previewWall(geometry: Geometry, origin: TilePoint, snapshot: Snapshot, economy: EconomyState, catalog: BuildingCatalog): Preview {
  const invalid = (message: string): Preview => ({ state: 'invalid', message });
  if (!snapshot.construction?.can_construct || catalog.version !== snapshot.catalog_version || !catalog.wall_rules) {
    return invalid('You must be alive and inside your town territory to deploy a Wall.');
  }
  const me = snapshot.players.find(p => p[0] === snapshot.me);
  const c = geometry.collision_px;
  const x = origin.x * TILE_SIZE + c.x + c.width / 2, y = origin.y * TILE_SIZE + c.y + c.height / 2;
  if (!me || Math.hypot(me[1] - x, me[2] - y) > catalog.wall_rules.placement_radius_px) return invalid('Move closer to the Wall placement tile.');
  return previewFootprint(geometry, origin, snapshot, economy, catalog);
}

export const wallErrorMessage = (reason: string): string => {
  const messages: Record<string, string> = {
    inventory_full: 'Inventory is full. The Wall is still at the factory.',
    output_unavailable: 'That Wall is no longer available. Check the factory again.',
    invalid_slot: 'That slot no longer contains the selected Wall.',
    out_of_reach: 'Move closer to the pickup or placement tile.',
    outside_territory: 'Stay inside your town territory and place the entire Wall within it.',
    not_alive: 'Wait until you respawn to collect or deploy Walls.',
    not_owned: 'You can only collect from your town’s factories.',
    not_mayor: 'Only the Mayor can collect and deploy Walls.',
    inactive_game: 'This game is no longer active.',
    authority_unavailable: 'Your town server is not ready. Try again shortly.',
    busy: 'Wait for the other action to finish.',
    occupied: 'That tile is already occupied.',
    invalid_terrain: 'A Wall must be placed on ground.',
    player_obstruction: 'A living player is in the placement area.',
  };
  return messages[reason] ?? 'The server rejected the Wall action.';
};
