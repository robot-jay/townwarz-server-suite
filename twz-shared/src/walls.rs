use crate::{EntityId, IVec2};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Copy, Serialize)]
pub struct WallRules {
    pub pickup_radius_px: u32,
    pub placement_radius_px: u32,
}

pub const WALL_RULES: WallRules = WallRules {
    pickup_radius_px: 48,
    placement_radius_px: 96,
};

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WallCommand {
    CollectWall {
        request_id: Uuid,
        factory_id: EntityId,
        item_id: EntityId,
    },
    DeployWall {
        request_id: Uuid,
        slot: usize,
        item_id: EntityId,
        origin_tile: IVec2,
    },
}

impl WallCommand {
    pub fn request_id(&self) -> Uuid {
        match *self {
            Self::CollectWall { request_id, .. } | Self::DeployWall { request_id, .. } => {
                request_id
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallError {
    InactiveGame,
    NotMayor,
    NotAlive,
    Busy,
    OutsideTerritory,
    AuthorityUnavailable,
    OutputUnavailable,
    NotOwned,
    OutOfReach,
    InventoryFull,
    InvalidSlot,
    InvalidTerrain,
    Occupied,
    PlayerObstruction,
}

#[derive(Serialize)]
pub struct WallResult {
    pub request_id: Uuid,
    pub error: Option<WallError>,
}

#[derive(Serialize)]
pub struct DeploymentView<'a> {
    #[serde(flatten)]
    pub instance: &'a crate::ItemBuildingInstance,
    pub origin_tile: IVec2,
    pub geometry: crate::GeometryDefinition,
}
